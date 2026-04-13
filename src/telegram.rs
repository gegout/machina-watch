// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · telegram.rs                                            │
// │                                                                         │
// │  Telegram Bot interface.  Runs as a background async task alongside     │
// │  the local web UI, adding Telegram as a second chat channel.            │
// │                                                                         │
// │  Architecture:                                                          │
// │    • Long-polling loop via Telegram Bot API getUpdates                  │
// │    • Authorization enforced by authz::is_authorized (allowlist only)   │
// │    • Slash commands → fast local summary (no AI cost)                   │
// │    • Free-text → chat_router::handle_question (same path as web UI)    │
// │    • Replies split to respect Telegram's 4096-char message limit        │
// │    • Errors are logged and retried — daemon never crashes               │
// │                                                                         │
// │  Supported Commands:                                                    │
// │    /start  /help  /status  /cpu  /memory  /disk  /logs                 │
// │    /changes  /optimize  /provider                                       │
// └─────────────────────────────────────────────────────────────────────────┘

use crate::ai::AiProvider;
use crate::authz::is_authorized;
use crate::chat_router;
use crate::config::{Config, TelegramConfig};
use crate::state::AppState;
use crate::telegram_utils::split_message;
use crate::types::{Insight, InsightSeverity, ProviderSource, Snapshot};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tracing::{error, info, warn};

// ─── Telegram Bot API response structures ─────────────────────────────────

#[derive(Deserialize)]
struct TgApiResponse<T> {
    ok: bool,
    result: Option<T>,
}

#[derive(Deserialize)]
struct Update {
    update_id: i64,
    message: Option<TgMessage>,
}

#[derive(Deserialize)]
struct TgMessage {
    #[serde(default)]
    from: Option<TgUser>,
    chat: TgChat,
    #[serde(default)]
    text: Option<String>,
}

#[derive(Deserialize)]
struct TgUser {
    id: i64,
    #[serde(default)]
    username: Option<String>,
}

#[derive(Deserialize)]
struct TgChat {
    id: i64,
}

#[derive(Serialize)]
struct SendMessagePayload<'a> {
    chat_id: i64,
    text: &'a str,
}

// ─── Static text ──────────────────────────────────────────────────────────

const WELCOME: &str = "\
🖥️ *Machina-Watch*

Your personal Ubuntu system administrator bot.
I monitor your machine in real-time and answer your questions.

Type /help to see available commands.";

const HELP: &str = "\
📋 *Available Commands*

/status   — overall machine health summary
/cpu      — CPU usage and top consumers
/memory   — RAM and swap pressure
/disk     — storage volumes and free space
/logs     — recent critical system errors
/changes  — recent metric changes
/optimize — top improvement suggestions
/provider — active AI provider chain

Or just ask me anything in plain text, for example:
  • \"Why is my machine slow?\"
  • \"What is using the most memory?\"
  • \"Are there any service crashes?\"";

const UNAUTHORIZED: &str = "🔒 Access denied.";

// ─── Main entry point ─────────────────────────────────────────────────────

/// Starts the Telegram polling loop.
/// This function runs indefinitely and is meant to be spawned as a Tokio task.
/// It never panics — all errors are logged and retried with backoff.
pub async fn run_telegram_loop(
    tg_config: TelegramConfig,
    app_state: Arc<AppState>,
    ai: Arc<AiProvider>,
) {
    // Resolve the bot token (supports "env:VAR_NAME" references)
    let token = Config::resolve_secret(&tg_config.bot_token);
    if token.is_empty() {
        error!("Telegram: bot_token is empty or env var unresolved — Telegram interface disabled");
        return;
    }

    // Validate config once at startup
    if let Err(e) = tg_config.validate(&token) {
        error!("Telegram: invalid configuration: {} — Telegram interface disabled", e);
        return;
    }

    // The client timeout MUST be longer than the long-poll timeout (poll_interval_seconds).
    // Otherwise, the client will drop the connection before Telegram has a chance to respond.
    let client_timeout = Duration::from_secs(tg_config.poll_interval_seconds + 10);
    
    let client = Client::builder()
        .timeout(client_timeout)
        .build()
        .expect("Failed to build HTTP client for Telegram");

    let poll_timeout = tg_config.poll_interval_seconds.max(1);
    info!("Telegram: polling started (timeout={}s, allowlist: {} users, {} chats)",
        poll_timeout,
        tg_config.allowed_user_ids.len(),
        tg_config.allowed_chat_ids.len());

    // Mark bot as enabled in the shared state (shown in web UI)
    app_state.telegram_set_connected(true).await;

    let mut offset: i64 = 0;

    loop {
        match poll_updates(&client, &token, offset, poll_timeout).await {
            Ok(updates) => {
                // First successful poll = confirmed connected
                app_state.telegram_set_connected(true).await;

                for update in updates {
                    offset = update.update_id + 1;

                    let msg = match update.message {
                        Some(m) => m,
                        None => continue,
                    };

                    let user_id  = msg.from.as_ref().map(|u| u.id).unwrap_or(0);
                    let chat_id  = msg.chat.id;
                    let username = msg.from.as_ref().and_then(|u| u.username.as_deref()).unwrap_or("unknown");
                    let text     = msg.text.unwrap_or_default();

                    if text.is_empty() { continue; }

                    // ── Authorization check ──────────────────────────────
                    if !is_authorized(
                        user_id,
                        chat_id,
                        &tg_config.allowed_user_ids,
                        &tg_config.allowed_chat_ids,
                    ) {
                        warn!("Telegram: unauthorized attempt — user_id={} chat_id={}", user_id, chat_id);
                        let _ = send_reply(&client, &token, chat_id, UNAUTHORIZED, tg_config.max_message_chars).await;
                        continue;
                    }

                    info!("Telegram: message from @{} (user_id={}): {:?}", username, user_id, &text[..text.len().min(80)]);

                    // Count this as a received message
                    app_state.telegram_message_received().await;

                    // Log to shared chat history for Web UI visibility
                    app_state.add_chat_message(crate::types::ChatMessage {
                        timestamp: chrono::Utc::now(),
                        text: text.clone(),
                        is_user: true,
                        channel: format!("Telegram (@{})", username),
                        provider: None,
                    }).await;

                    // ── Dispatch ─────────────────────────────────────────
                    let reply = dispatch(&text, app_state.clone(), ai.clone()).await;

                    match send_reply(&client, &token, chat_id, &reply, tg_config.max_message_chars).await {
                        Ok(()) => {
                            app_state.telegram_message_sent().await;
                            // Log the reply to shared history
                            app_state.add_chat_message(crate::types::ChatMessage {
                                timestamp: chrono::Utc::now(),
                                text: reply,
                                is_user: false,
                                channel: "Telegram".to_string(),
                                provider: None, // Could be enhanced to track provider in dispatch
                            }).await;
                        },
                        Err(e) => {
                            error!("Telegram: failed to send reply to chat_id={}: {}", chat_id, e);
                            app_state.telegram_set_error(&e).await;
                        }
                    }
                }
            }
            Err(e) => {
                error!("Telegram: getUpdates failed: {} — backing off 10s", e);
                app_state.telegram_set_error(&e).await;
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
        }
    }
}

// ─── Telegram API helpers ──────────────────────────────────────────────────

/// Calls `getUpdates` with long-polling.  Returns new Update objects.
async fn poll_updates(
    client: &Client,
    token: &str,
    offset: i64,
    timeout_secs: u64,
) -> Result<Vec<Update>, String> {
    let url = format!("https://api.telegram.org/bot{}/getUpdates", token);
    let res = client
        .get(&url)
        .query(&[
            ("offset",  offset.to_string()),
            ("timeout", timeout_secs.to_string()),
            ("limit",   "100".to_string()),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    let body: TgApiResponse<Vec<Update>> = res.json().await.map_err(|e| e.to_string())?;

    if !body.ok {
        return Err("Telegram API returned ok=false from getUpdates".to_string());
    }

    Ok(body.result.unwrap_or_default())
}

/// Sends a text reply to a Telegram chat, splitting if needed.
async fn send_reply(
    client: &Client,
    token: &str,
    chat_id: i64,
    text: &str,
    max_chars: usize,
) -> Result<(), String> {
    let url = format!("https://api.telegram.org/bot{}/sendMessage", token);
    let parts = split_message(text, max_chars);

    for part in parts {
        let payload = SendMessagePayload { chat_id, text: &part };
        let res = client
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !res.status().is_success() {
            let status = res.status();
            let body   = res.text().await.unwrap_or_default();
            return Err(format!("Telegram sendMessage {} — {}", status, body));
        }
    }

    Ok(())
}

// ─── Command dispatcher ────────────────────────────────────────────────────

/// Routes incoming text to a response.
/// Slash commands use local data for instant, zero-AI-cost replies.
/// Free-text questions go through the full AI pipeline via chat_router.
async fn dispatch(
    text: &str,
    app_state: Arc<AppState>,
    ai: Arc<AiProvider>,
) -> String {
    let trimmed = text.trim();
    let cmd = trimmed.split_whitespace().next().unwrap_or("").to_lowercase();

    // Static commands — no snapshot needed
    match cmd.as_str() {
        "/start" => return WELCOME.to_string(),
        "/help"  => return HELP.to_string(),
        _ => {}
    }

    // Commands that need system data
    let snapshot = app_state.get_latest_snapshot().await;
    let insights = app_state.get_insights().await;

    match cmd.as_str() {
        "/status"   => format_status(snapshot.as_ref(), &insights),
        "/cpu"      => format_cpu(snapshot.as_ref(), &insights),
        "/memory"   => format_memory(snapshot.as_ref(), &insights),
        "/disk"     => format_disk(snapshot.as_ref()),
        "/logs"     => format_logs(snapshot.as_ref()),
        "/optimize" => format_optimize(&insights),
        "/provider" => {
            let cfg = app_state.config.read().await.clone();
            format_provider(&cfg)
        }
        "/changes"  => format_changes(app_state.clone()).await,

        // Everything else → AI (including unknown slash commands stripped of /)
        _ => {
            let question = if trimmed.starts_with('/') {
                // Treat unknown /command as a natural language question
                trimmed.trim_start_matches('/').replace('_', " ")
            } else {
                trimmed.to_string()
            };

            let answer = chat_router::handle_question(&question, app_state, ai).await;
            let mode = fmt_source(&answer.source);
            format!("{}\n\n🤖 Mode: {}", answer.text, mode)
        }
    }
}

// ─── Formatters ───────────────────────────────────────────────────────────

fn format_status(snap: Option<&Snapshot>, insights: &[Insight]) -> String {
    let snap = match snap {
        Some(s) => s,
        None    => return "⏳ No snapshot available yet. Please wait a moment.".to_string(),
    };

    let mem_pct  = pct(snap.memory_used, snap.memory_total);
    let swap_pct = if snap.swap_total > 0 { pct(snap.swap_used, snap.swap_total) } else { 0.0 };

    let mut s = format!(
        "🖥️ Machine Status\n\
         \n\
         CPU:  {:.1}%  │  Load: {:.2}\n\
         RAM:  {:.1} / {:.1} GB  ({:.0}%)\n\
         Swap: {:.1} / {:.1} GB  ({:.0}%)\n\
         Processes: {}\n",
        snap.cpu_global_usage,
        snap.load_avg_1m,
        gbf(snap.memory_used), gbf(snap.memory_total), mem_pct,
        gbf(snap.swap_used),   gbf(snap.swap_total),   swap_pct,
        snap.process_count,
    );

    let warnings: Vec<_> = insights.iter().filter(|i| i.severity >= InsightSeverity::Warning).collect();
    if warnings.is_empty() {
        s.push_str("\n✅ No warnings — system healthy");
    } else {
        s.push_str("\n⚠️ Alerts:");
        for w in warnings.iter().take(5) {
            s.push_str(&format!("\n  [{}] {}", severity_tag(&w.severity), w.summary));
        }
    }

    s
}

fn format_cpu(snap: Option<&Snapshot>, insights: &[Insight]) -> String {
    let snap = match snap {
        Some(s) => s,
        None    => return "⏳ No snapshot available yet.".to_string(),
    };

    let mut s = format!(
        "⚙️ CPU\n\nUsage: {:.1}%  │  Load 1m: {:.2}  │  Load 5m: {:.2}\n\nTop CPU Consumers:",
        snap.cpu_global_usage, snap.load_avg_1m, snap.load_avg_5m,
    );

    for (i, p) in snap.top_cpu_processes.iter().take(8).enumerate() {
        s.push_str(&format!("\n  {}. {:<20} {:.1}%", i + 1, truncate(&p.name, 20), p.cpu_usage));
    }

    let cpu_insights: Vec<_> = insights.iter()
        .filter(|i| i.category.contains("CPU") || i.category.contains("Load"))
        .collect();
    if !cpu_insights.is_empty() {
        s.push_str("\n\n⚠️ Insights:");
        for i in cpu_insights {
            s.push_str(&format!("\n  • {}", i.summary));
        }
    }

    s
}

fn format_memory(snap: Option<&Snapshot>, insights: &[Insight]) -> String {
    let snap = match snap {
        Some(s) => s,
        None    => return "⏳ No snapshot available yet.".to_string(),
    };

    let mem_pct  = pct(snap.memory_used, snap.memory_total);
    let swap_pct = if snap.swap_total > 0 { pct(snap.swap_used, snap.swap_total) } else { 0.0 };

    let mut s = format!(
        "🧠 Memory & Swap\n\
         \n\
         RAM:  {:.1} / {:.1} GB  ({:.0}%)\n\
         Swap: {:.1} / {:.1} GB  ({:.0}%)\n\
         \n\
         Top Memory Consumers:",
        gbf(snap.memory_used), gbf(snap.memory_total), mem_pct,
        gbf(snap.swap_used),   gbf(snap.swap_total),   swap_pct,
    );

    for (i, p) in snap.top_mem_processes.iter().take(8).enumerate() {
        s.push_str(&format!("\n  {}. {:<20} {:.1} GB", i + 1, truncate(&p.name, 20), gbf(p.memory_bytes)));
    }

    let mem_insights: Vec<_> = insights.iter()
        .filter(|i| i.category == "Memory" || i.category == "Swap")
        .collect();
    if !mem_insights.is_empty() {
        s.push_str("\n\n⚠️ Insights:");
        for i in mem_insights {
            s.push_str(&format!("\n  • {}\n    → {}", i.summary, i.suggested_action));
        }
    }

    s
}

fn format_disk(snap: Option<&Snapshot>) -> String {
    let snap = match snap {
        Some(s) => s,
        None    => return "⏳ No snapshot available yet.".to_string(),
    };

    let mut s = "💾 Storage Volumes\n".to_string();

    for d in &snap.disks {
        let free_gb  = d.available_bytes as f64 / (1024.0_f64).powi(3);
        let total_gb = d.total_bytes     as f64 / (1024.0_f64).powi(3);
        let icon = if d.usage_percent > 90.0 { "🔴" } else if d.usage_percent > 75.0 { "🟡" } else { "🟢" };
        s.push_str(&format!(
            "\n{}  {}\n    {:.1} GB total  │  {:.1} GB free  │  {:.0}% used",
            icon,
            truncate(&d.mount_point, 35),
            total_gb, free_gb, d.usage_percent,
        ));
    }

    s
}

fn format_logs(snap: Option<&Snapshot>) -> String {
    let snap = match snap {
        Some(s) => s,
        None    => return "⏳ No snapshot available yet.".to_string(),
    };

    if snap.recent_errors.is_empty() {
        return "📋 Logs\n\n✅ No critical errors in the current boot journal.".to_string();
    }

    let mut s = format!("📋 Logs\n\n🚨 {} critical error(s) detected:\n", snap.recent_errors.len());
    for e in snap.recent_errors.iter().take(10) {
        // Trim line to avoid huge walls of text on mobile
        s.push_str(&format!("• {}\n", truncate(e, 120)));
    }
    s.push_str("\n→ Use `/optimize` for suggested actions, or ask me to explain a specific error.");
    s
}

fn format_optimize(insights: &[Insight]) -> String {
    if insights.is_empty() || insights.iter().all(|i| i.severity == InsightSeverity::Info) {
        return "💡 Optimize\n\n✅ System is healthy — no optimizations needed right now.".to_string();
    }

    let mut s = "💡 Top Recommendations\n".to_string();
    let mut ranked: Vec<_> = insights.iter().filter(|i| i.severity >= InsightSeverity::Warning).collect();
    ranked.sort_by(|a, b| b.severity.cmp(&a.severity));

    for (i, ins) in ranked.iter().take(5).enumerate() {
        s.push_str(&format!(
            "\n{}. [{}] {}\n   → {}",
            i + 1,
            severity_tag(&ins.severity),
            ins.summary,
            ins.suggested_action,
        ));
    }

    s
}

fn format_provider(config: &Config) -> String {
    if !config.ai.enabled {
        return "🤖 Provider\n\nLocal Rules only (AI disabled in config).".to_string();
    }

    let mut chain = Vec::new();
    if config.ai.try_openai_first {
        if let Some(oa) = &config.ai.openai {
            chain.push(format!("OpenAI ({})", oa.model));
        }
        if let Some(ol) = &config.ai.ollama {
            chain.push(format!("Ollama ({})", ol.model));
        }
    } else {
        if let Some(ol) = &config.ai.ollama {
            chain.push(format!("Ollama ({})", ol.model));
        }
        if let Some(oa) = &config.ai.openai {
            chain.push(format!("OpenAI ({})", oa.model));
        }
    }
    chain.push("Local Rules".to_string());

    format!("🤖 Provider Chain\n\n{}", chain.join("\n  → "))
}

async fn format_changes(app_state: Arc<AppState>) -> String {
    let snaps = app_state.get_recent_snapshots(6).await;

    if snaps.len() < 2 {
        return "🔄 Changes\n\nNot enough history yet — need at least 2 scans. Try again shortly.".to_string();
    }

    let newest = &snaps[0];
    let oldest = &snaps[snaps.len() - 1];
    let mut changes = Vec::new();

    // CPU delta
    let cpu_d = newest.cpu_global_usage - oldest.cpu_global_usage;
    if cpu_d.abs() > 5.0 {
        changes.push(format!("CPU:  {:+.1}% (was {:.1}%, now {:.1}%)",
            cpu_d, oldest.cpu_global_usage, newest.cpu_global_usage));
    }

    // Memory delta
    let mem_d = newest.memory_used as i64 - oldest.memory_used as i64;
    let mem_d_gb = mem_d as f64 / (1024.0_f64).powi(3);
    if mem_d_gb.abs() > 0.1 {
        changes.push(format!("RAM:  {:+.2} GB (was {:.1} GB, now {:.1} GB)",
            mem_d_gb, gbf(oldest.memory_used), gbf(newest.memory_used)));
    }

    // Swap delta
    let swap_d = newest.swap_used as i64 - oldest.swap_used as i64;
    let swap_d_gb = swap_d as f64 / (1024.0_f64).powi(3);
    if swap_d_gb.abs() > 0.05 {
        changes.push(format!("Swap: {:+.2} GB (was {:.1} GB, now {:.1} GB)",
            swap_d_gb, gbf(oldest.swap_used), gbf(newest.swap_used)));
    }

    // Process count delta
    let proc_d = newest.process_count as i64 - oldest.process_count as i64;
    if proc_d.abs() > 10 {
        changes.push(format!("Procs: {:+} (was {}, now {})",
            proc_d, oldest.process_count, newest.process_count));
    }

    if changes.is_empty() {
        return format!("🔄 Changes\n\nNo significant changes detected across {} scans.", snaps.len());
    }

    format!("🔄 Changes (last {} scans)\n\n{}", snaps.len(), changes.join("\n"))
}

fn fmt_source(source: &ProviderSource) -> String {
    match source {
        ProviderSource::LocalRules    => "local rules".to_string(),
        ProviderSource::Ollama(m)     => format!("local rules + ollama/{}", m),
        ProviderSource::OpenAI(m)     => format!("local rules + openai/{}", m),
    }
}

fn severity_tag(s: &InsightSeverity) -> &'static str {
    match s {
        InsightSeverity::Critical => "CRITICAL",
        InsightSeverity::Warning  => "WARNING",
        InsightSeverity::Info     => "INFO",
    }
}

/// Converts bytes to GB as f64.
fn gbf(bytes: u64) -> f64 {
    bytes as f64 / (1024.0_f64).powi(3)
}

/// Calculates a percentage (0–100) of used/total, handling zero denominator.
fn pct(used: u64, total: u64) -> f32 {
    if total == 0 { return 0.0; }
    (used as f64 / total as f64 * 100.0) as f32
}

/// Truncates a string to max_len characters, appending "…" if truncated.
fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}…", &s[..max_len.saturating_sub(1)])
    }
}
