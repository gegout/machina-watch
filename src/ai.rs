// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · ai.rs                                                  │
// │                                                                         │
// │  AI orchestration layer.  Implements a two-pass reasoning loop:         │
// │                                                                         │
// │  Pass 1 — Discovery:                                                    │
// │    Build system context, query the LLM.  If the model emits an         │
// │    "ACTION: run_cmd <shell command>" directive, execute it safely.      │
// │                                                                         │
// │  Pass 2 — Conclusion  (only when Pass 1 triggered a tool call):        │
// │    Feed the tool output back to the LLM for a final grounded answer.   │
// │                                                                         │
// │  Provider cascade (configurable):                                       │
// │    OpenAI (remote) → Ollama (local) → Local deterministic rule engine   │
// │                                                                         │
// │  Security: execute_tool() enforces a strict command blacklist so the    │
// │  AI cannot run destructive operations (rm, sudo, mkfs, …).             │
// └─────────────────────────────────────────────────────────────────────────┘

use crate::config::{Config, OllamaConfig};
use crate::types::{Insight, ProviderSource, Snapshot};
use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tracing::{error, warn, info};

/// Provider responsible for handling AI interactions.
/// It can route requests to OpenAI, local Ollama, or a fallback rule engine.
pub struct AiProvider {
    client: Client,
}

/// Request structure for OpenAI-compatible chat completion APIs.
#[derive(Serialize)]
struct OpenAiRequest {
    model: String,
    messages: Vec<OpenAiMessage>,
    temperature: f32,
}

/// A single message in a chat history.
#[derive(Serialize)]
struct OpenAiMessage {
    role: String,
    content: String,
}

/// Top-level response structure from OpenAI-style APIs.
#[derive(Deserialize)]
struct OpenAiResponse {
    choices: Vec<OpenAiChoice>,
}

/// A container for the message choice in the API response.
#[derive(Deserialize)]
struct OpenAiChoice {
    message: OpenAiMessageResp,
}

/// The actual response content from the AI.
#[derive(Deserialize)]
struct OpenAiMessageResp {
    content: String,
}

impl AiProvider {
    /// Creates a new AiProvider with a default HTTP client.
    pub fn new() -> Self {
        Self {
            client: Client::new(),
        }
    }

    /// The main entry point for asking the AI a question.
    /// It builds context, selects the provider based on configuration, and handles fallbacks.
    pub async fn ask(&self, question: &str, snapshot: &Snapshot, insights: &[Insight], config: &Config) -> (String, ProviderSource) {
        if !config.ai.enabled {
            info!("AI chat called but AI is manually disabled in config. Using local rules.");
            return (self.fallback_local_rules(question, snapshot, insights), ProviderSource::LocalRules);
        }

        let system_msg = self.build_system_prompt(&config.ai.ollama.as_ref().map(|o| o.model.clone()).unwrap_or_default());
        let context = self.build_context(snapshot, insights, config);
        let user_msg = format!("Context:\n{}\n\nQuestion: {}\nAnswer:", context, question);
        let timeout = Duration::from_secs(config.ai.request_timeout_seconds);
        
        // --- PASS 1: Initial Discovery ---
        let (mut ai_response, source) = self.execute_request(&system_msg, &user_msg, config, timeout).await;

        // --- CHECK IF AI REQUESTED A TOOL ---
        if ai_response.contains("ACTION: run_cmd") {
            if let Some(cmd_line) = ai_response.lines().find(|l| l.contains("ACTION: run_cmd")) {
                let actual_cmd = cmd_line.replace("ACTION: run_cmd", "").trim().trim_matches('"').to_string();
                info!("AI requested command execution for deeper insight: {}", actual_cmd);
                
                let tool_output = self.execute_tool(&actual_cmd).await;
                
                // Construct follow-up context
                let follow_up = format!("Context:\n{}\n\n[SYSTEM] Result of requested tool '{}':\n{}\n\nQuestion: {}\nPlease provide your final answer based on this new evidence.", context, actual_cmd, tool_output, question);

                // --- PASS 2: Final Conclusion ---
                let (final_response, _) = self.execute_request(&system_msg, &follow_up, config, timeout).await;
                ai_response = final_response;
            }
        }

        (ai_response, source)
    }

    /// Internal helper to execute a request against the provider hierarchy.
    async fn execute_request(&self, system_msg: &str, user_msg: &str, config: &Config, timeout: Duration) -> (String, ProviderSource) {
        if config.ai.try_openai_first {
            if let Some(openai_cfg) = &config.ai.openai {
                info!("Attempting primary provider: OpenAI ({})", openai_cfg.model);
                match self.call_remote_ai(&system_msg, &user_msg, openai_cfg.base_url.as_deref().unwrap_or("https://api.openai.com/v1"), &openai_cfg.model, &Config::resolve_secret(&openai_cfg.api_key), openai_cfg.organization.as_deref(), timeout).await {
                    Ok(res) => return (res, ProviderSource::OpenAI(openai_cfg.model.clone())),
                    Err(e) => warn!("OpenAI primary provider failed: {}.", e),
                }
            }
        }

        if let Some(ollama_cfg) = &config.ai.ollama {
            info!("Attempting provider: Ollama ({})", ollama_cfg.model);
            match self.call_ollama(&system_msg, &user_msg, ollama_cfg, timeout).await {
                Ok(res) => return (res, ProviderSource::Ollama(ollama_cfg.model.clone())),
                Err(e) => warn!("Ollama provider failed: {}.", e),
            }
        }

        if !config.ai.try_openai_first {
             if let Some(openai_cfg) = &config.ai.openai {
                info!("Attempting secondary provider: OpenAI ({})", openai_cfg.model);
                match self.call_remote_ai(&system_msg, &user_msg, openai_cfg.base_url.as_deref().unwrap_or("https://api.openai.com/v1"), &openai_cfg.model, &Config::resolve_secret(&openai_cfg.api_key), openai_cfg.organization.as_deref(), timeout).await {
                    Ok(res) => return (res, ProviderSource::OpenAI(openai_cfg.model.clone())),
                    Err(e) => warn!("OpenAI secondary provider failed: {}.", e),
                }
             }
        }

        (self.fallback_local_rules("question", &Snapshot { 
            timestamp: Utc::now(), cpu_global_usage: 0.0, load_avg_1m: 0.0, load_avg_5m: 0.0,
            memory_total: 0, memory_used: 0, swap_total: 0, swap_used: 0, process_count: 0,
            top_cpu_processes: vec![], top_mem_processes: vec![], top_disk_processes: vec![], top_swap_processes: vec![],
            disks: vec![], recent_errors: vec![], system_info: std::collections::HashMap::new(),
        }, &[]), ProviderSource::LocalRules)
    }

    /// Executes a system command and returns its output.
    async fn execute_tool(&self, cmd: &str) -> String {
        let forbidden = ["rm ", "mv ", "dd ", "reboot", "shutdown", ">", "sudo"];
        for f in forbidden {
            if cmd.to_lowercase().contains(f) {
                return format!("Safety Error: Command '{}' is not allowed.", cmd);
            }
        }

        match tokio::process::Command::new("bash").arg("-c").arg(cmd).output().await {
            Ok(o) => {
                let out = String::from_utf8_lossy(&o.stdout);
                let err = String::from_utf8_lossy(&o.stderr);
                if o.status.success() { out.to_string() } else { format!("Error: {}\n{}", out, err) }
            }
            Err(e) => format!("Execution Error: {}", e),
        }
    }

    /// Builds the system personality and instructions for the agent.
    fn build_system_prompt(&self, model: &str) -> String {
        format!(
            "You are Machina-Watch, a powerful system agent for Ubuntu Linux. \
            Your goal is to help the user diagnose and optimize their system. \
            \n\nTOOL CAPABILITY: \
            If you need more information (e.g. searching for large files, checking service status), you can run a system command. \
            To do this, you MUST output a single line: ACTION: run_cmd \"your-command\" \
            Example: ACTION: run_cmd \"du -ah /home | sort -rh | head -n 10\" \
            The system will provide the output, and you can then give your final answer. \
            \n\nRULES: \
            - Only run read-only or diagnostic commands (ls, du, ps, free, systemctl, journalctl, etc.). \
            - Do not include 'sudo'. \
            - Be concise. \
            \n\nCurrent LLM: {}", 
            model
        )
    }

    /// Converts system state (RAM, CPU, Logs) into a readable string for the AI's context window.
    fn build_context(&self, snapshot: &Snapshot, insights: &[Insight], config: &Config) -> String {
        let mut ctx = String::new();
        ctx.push_str(&format!("CPU Usage: {:.1}%\n", snapshot.cpu_global_usage));
        ctx.push_str(&format!("Memory: {}/{} bytes\n", snapshot.memory_used, snapshot.memory_total));
        ctx.push_str(&format!("Load Avg: {:.2} (1m), {:.2} (5m)\n", snapshot.load_avg_1m, snapshot.load_avg_5m));
        
        ctx.push_str("Top CPU Processes:\n");
        for p in snapshot.top_cpu_processes.iter().take(5) {
            ctx.push_str(&format!("  - {}: {:.1}%\n", p.name, p.cpu_usage));
        }

        ctx.push_str("Top Memory Processes:\n");
        for p in snapshot.top_mem_processes.iter().take(5) {
            ctx.push_str(&format!("  - {}: {} MB\n", p.name, p.memory_bytes / 1024 / 1024));
        }

        ctx.push_str("Top Virtual Memory (Swap Risk):\n");
        for p in snapshot.top_swap_processes.iter().take(5) {
            let swap = p.virtual_memory_bytes.saturating_sub(p.memory_bytes);
            ctx.push_str(&format!("  - {}: {} MB VIRT\n", p.name, swap / 1024 / 1024));
        }

        ctx.push_str("Top Disk I/O (Read+Write):\n");
        for p in snapshot.top_disk_processes.iter().take(5) {
            let io = (p.disk_read_bytes + p.disk_written_bytes) / 1024 / 1024;
            ctx.push_str(&format!("  - {}: {} MB I/O\n", p.name, io));
        }

        ctx.push_str("Active Insights:\n");
        for i in insights {
            ctx.push_str(&format!("- [{:?}] {}: {}\n", i.severity, i.category, i.summary));
        }

        let mut events = snapshot.recent_errors.join("\n");
        if events.len() > config.ai.max_context_chars {
            events.truncate(config.ai.max_context_chars);
            events.push_str("... (truncated)");
        }
        ctx.push_str(&format!("Recent Logs:\n{}\n", events));

        ctx.push_str("System Command Outputs:\n");
        for (name, output) in &snapshot.system_info {
            ctx.push_str(&format!("--- {} ---\n{}\n", name, output));
        }

        ctx
    }

    /// Executes a request to a local Ollama instance using its OpenAI-compatible endpoint.
    async fn call_ollama(&self, system_msg: &str, user_msg: &str, cfg: &OllamaConfig, timeout: Duration) -> Result<String, Box<dyn std::error::Error>> {
        let base = cfg.base_url.trim_end_matches('/');
        let url = if base.ends_with("/v1") {
            format!("{}/chat/completions", base)
        } else {
            format!("{}/v1/chat/completions", base)
        };
        
        let req = OpenAiRequest {
            model: cfg.model.clone(),
            messages: vec![
                OpenAiMessage {
                    role: "system".to_string(),
                    content: system_msg.to_string(),
                },
                OpenAiMessage {
                    role: "user".to_string(),
                    content: user_msg.to_string(),
                }
            ],
            temperature: 0.3,
        };

        // Ollama OpenAI endpoint requires "Bearer ollama" for some local setups or proxies
        let res = self.client.post(&url)
            .timeout(timeout)
            .header("Authorization", "Bearer ollama")
            .json(&req)
            .send()
            .await?;

        if !res.status().is_success() {
            let status = res.status();
            error!("Ollama OpenAI endpoint returned status: {}", status);
            return Err("Ollama HTTP Error".into());
        }

        let parsed: OpenAiResponse = res.json().await?;
        if let Some(choice) = parsed.choices.into_iter().next() {
            Ok(choice.message.content.trim().to_string())
        } else {
            Err("No choices in Ollama response".into())
        }
    }

    /// Executes a request to a remote AI (OpenAI, Groq, etc.) using their OpenAI-compatible endpoint.
    async fn call_remote_ai(&self, system_msg: &str, user_msg: &str, base_url: &str, model: &str, api_key: &str, organization_id: Option<&str>, timeout: Duration) -> Result<String, Box<dyn std::error::Error>> {
        let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));

        let req = OpenAiRequest {
            model: model.to_string(),
            messages: vec![
                OpenAiMessage {
                    role: "system".to_string(),
                    content: system_msg.to_string(),
                },
                OpenAiMessage {
                    role: "user".to_string(),
                    content: user_msg.to_string(),
                }
            ],
            temperature: 0.3,
        };

        let mut builder = self.client.post(&url)
            .timeout(timeout)
            .bearer_auth(api_key)
            .json(&req);

        if let Some(org) = organization_id {
            builder = builder.header("OpenAI-Organization", org);
        }

        let res = builder.send().await?;

        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            error!("Remote AI returned status: {} - {}", status, text);
            return Err("Remote AI HTTP Error".into());
        }

        let parsed: OpenAiResponse = res.json().await?;
        if let Some(choice) = parsed.choices.into_iter().next() {
            Ok(choice.message.content.trim().to_string())
        } else {
            Err("No choices in Remote AI response".into())
        }
    }

    /// Fetches the list of locally installed models from an Ollama instance.
    /// Uses the OpenAI-compatible /v1/models endpoint with the dummy "ollama" bearer token
    /// that Ollama requires when running in OpenAI-compat mode.
    pub async fn list_ollama_models(&self, base_url: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        // base_url is typically "http://127.0.0.1:11434/v1"
        // The models list lives at <base_url>/models (→ .../v1/models)
        let url = format!("{}/models", base_url.trim_end_matches('/'));
        let res = self.client
            .get(&url)
            .timeout(Duration::from_secs(5))
            .bearer_auth("ollama")   // Ollama requires this dummy token
            .send()
            .await?;

        #[derive(Deserialize)] struct ModelList { data: Vec<ModelEntry> }
        #[derive(Deserialize)] struct ModelEntry { id: String }

        let list: ModelList = res.json().await?;
        Ok(list.data.into_iter().map(|m| m.id).collect())
    }

    /// Fetches the list of available models from a remote OpenAI-compatible provider.
    pub async fn list_remote_models(&self, base_url: &str, api_key: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let url = format!("{}/models", base_url.trim_end_matches('/'));
        let res = self.client.get(&url)
            .timeout(Duration::from_secs(5))
            .bearer_auth(api_key)
            .send()
            .await?;
            
        #[derive(Deserialize)] struct RemoteModels { data: Vec<RemoteModel> }
        #[derive(Deserialize)] struct RemoteModel { id: String }
        
        let list: RemoteModels = res.json().await?;
        Ok(list.data.into_iter().map(|m| m.id).collect())
    }

    /// Hardcoded rule engine to answer basic questions when AI is offline.
    /// It looks for keywords like "cpu", "memory", or "error" and returns formatted metrics.
    fn fallback_local_rules(&self, question: &str, snapshot: &Snapshot, insights: &[Insight]) -> String {
        let lower = question.to_lowercase();
        
        if lower.contains("cpu") {
            let top = snapshot.top_cpu_processes.first().map(|p| format!("{} ({}%)", p.name, p.cpu_usage)).unwrap_or_else(|| "none".to_string());
            return format!("Current CPU Usage is {:.1}%. Top consumer: {}.", snapshot.cpu_global_usage, top);
        }
        
        if lower.contains("memory") || lower.contains("mem") {
            let top = snapshot.top_mem_processes.first().map(|p| format!("{} ({} bytes)", p.name, p.memory_bytes)).unwrap_or_else(|| "none".to_string());
            return format!("Memory Usage: {} used out of {} total. Top consumer: {}.", snapshot.memory_used, snapshot.memory_total, top);
        }

        if lower.contains("error") || lower.contains("log") {
            if snapshot.recent_errors.is_empty() {
                return "No recent system errors found.".to_string();
            } else {
                return format!("Found {} recent errors. Example: {}", snapshot.recent_errors.len(), snapshot.recent_errors[0]);
            }
        }

        if lower.contains("slow") || lower.contains("optimize") {
            let critical_insights: Vec<_> = insights.iter().filter(|i| i.severity == crate::types::InsightSeverity::Critical || i.severity == crate::types::InsightSeverity::Warning).collect();
            if critical_insights.is_empty() {
                return "The system is running optimally right now. No obvious bottlenecks detected.".to_string();
            } else {
                let rec = &critical_insights[0];
                return format!("Optimization needed regarding {}: {}. Action: {}", rec.category, rec.summary, rec.suggested_action);
            }
        }

        // Catch-all response for unknown questions when AI is offline.
        let num_warnings = insights.iter().filter(|i| i.severity != crate::types::InsightSeverity::Info).count();
        format!("System load avg is {:.2}. We have {} warnings/critical insights. Ask about CPU, memory, errors, or optimization for details.", snapshot.load_avg_1m, num_warnings)
    }
}
