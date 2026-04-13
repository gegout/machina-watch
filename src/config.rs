// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · config.rs                                              │
// │                                                                         │
// │  Configuration layer.  Defines the TOML-backed Config struct and        │
// │  provides helpers to:                                                   │
// │    • Load or auto-create ~/.machina-watch/config.toml on first run      │
// │    • Save updated settings back to disk                                 │
// │    • Resolve secrets stored as environment-variable references          │
// └─────────────────────────────────────────────────────────────────────────┘

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tracing::info;
use tokio::fs;

/// Root configuration structure for the application.
/// Maps to the TOML structure in config.toml.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Config {
    /// Port for the local web UI
    pub port: u16,
    /// How often to scan system metrics (CPU, RAM, etc.)
    pub scan_interval_seconds: u64,
    /// How often to check for config file changes for hot-reloading
    pub config_reload_interval_seconds: u64,
    /// How often to check system logs for critical errors
    pub log_check_interval_seconds: u64,
    /// How long to keep historical snapshots in memory
    pub state_retention_minutes: u64,
    /// Maximum number of recent log events to keep in the buffer
    pub max_log_events_kept: usize,
    /// Whether to parse /dev/kmsg for kernel logs
    pub enable_kernel_logs: bool,
    /// Whether to read system journal logs
    pub enable_system_logs: bool,
    /// Number of top processes to track in snapshots
    pub top_n_processes: usize,
    /// Percentage threshold for disk usage warnings
    pub disk_warning_threshold_percent: f32,
    /// Percentage threshold for memory usage warnings
    pub memory_warning_threshold_percent: f32,
    /// Percentage threshold for swap usage warnings
    pub swap_warning_threshold_percent: f32,
    /// Log level for the daemon (e.g., info, debug, warn)
    pub log_level: String,
    /// AI-specific configuration
    pub ai: AiConfig,
    /// Telegram bot configuration (optional — disabled by default)
    pub telegram: Option<TelegramConfig>,
}

/// Configuration for AI features and providers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AiConfig {
    /// Enable/Disable the AI chat engine entirely
    pub enabled: bool,
    /// Priority flag to attempt OpenAI before Ollama
    pub try_openai_first: bool,
    /// Timeout for AI network requests
    pub request_timeout_seconds: u64,
    /// Max number of recent events to send as context to the AI
    pub max_context_events: usize,
    /// Max characters to send to the AI provider
    pub max_context_chars: usize,
    /// How long to cache AI responses in memory
    pub cache_ttl_seconds: u64,
    /// Whether to allow requests to external public APIs
    pub allow_external_calls: bool,
    /// Configuration for local Ollama provider
    pub ollama: Option<OllamaConfig>,
    /// Configuration for OpenAI-compatible providers
    pub openai: Option<OpenAiConfig>,
}

/// Settings for the Ollama local AI provider.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OllamaConfig {
    /// Base URL (e.g., http://localhost:11434/v1)
    pub base_url: String,
    /// The model name to use (e.g., gemma4:e2b)
    pub model: String,
}

/// Settings for OpenAI or OpenAI-compatible remote providers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OpenAiConfig {
    /// API Key (can be "env:VAR_NAME")
    pub api_key: String,
    /// Model name (e.g., gpt-4o)
    pub model: String,
    /// Optional custom base URL (for vLLM, Groq, etc.)
    pub base_url: Option<String>,
    /// Optional organization ID
    pub organization: Option<String>,
}

/// Configuration for the Telegram Bot interface.
/// The bot token must never be committed to source control.
/// Use `"env:TELEGRAM_BOT_TOKEN"` to read it from the environment.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TelegramConfig {
    /// Enable or disable the Telegram interface entirely
    pub enabled: bool,
    /// Bot token from BotFather — use "env:VAR" to read from environment
    pub bot_token: String,
    /// Polling mode (only "polling" is supported in v1)
    pub mode: String,
    /// How many seconds each getUpdates long-poll request waits
    pub poll_interval_seconds: u64,
    /// Telegram user IDs allowed to chat with the bot
    pub allowed_user_ids: Vec<i64>,
    /// Telegram chat IDs allowed to receive bot replies (groups, channels)
    pub allowed_chat_ids: Vec<i64>,
    /// Maximum characters per Telegram message (Telegram limit is 4096)
    pub max_message_chars: usize,
    /// HTTP request timeout when calling the Telegram API
    pub request_timeout_seconds: u64,
}

impl TelegramConfig {
    /// Validates the Telegram configuration at startup.
    /// Returns an error string describing what is wrong, or Ok(()) if valid.
    pub fn validate(&self, resolved_token: &str) -> Result<(), String> {
        if !self.enabled { return Ok(()); }

        if resolved_token.is_empty() {
            return Err("telegram.bot_token is empty or the env var could not be resolved".to_string());
        }
        if self.poll_interval_seconds == 0 {
            return Err("telegram.poll_interval_seconds must be >= 1".to_string());
        }
        if self.allowed_user_ids.is_empty() && self.allowed_chat_ids.is_empty() {
            return Err(
                "telegram.allowed_user_ids and allowed_chat_ids are both empty — \
                 nobody can access the bot (add at least one user ID)".to_string()
            );
        }
        if self.mode != "polling" {
            return Err(format!(
                "telegram.mode '{}' is not supported; only 'polling' is available",
                self.mode
            ));
        }
        Ok(())
    }
}

impl Default for Config {
    /// Provides sensible defaults for a new installation.
    fn default() -> Self {
        Self {
            port: 8765,
            scan_interval_seconds: 15,
            config_reload_interval_seconds: 10,
            log_check_interval_seconds: 60,
            state_retention_minutes: 60,
            max_log_events_kept: 500,
            enable_kernel_logs: true,
            enable_system_logs: true,
            top_n_processes: 10,
            disk_warning_threshold_percent: 85.0,
            memory_warning_threshold_percent: 85.0,
            swap_warning_threshold_percent: 60.0,
            log_level: "info".to_string(),
            ai: AiConfig {
                enabled: false,
                try_openai_first: false,
                request_timeout_seconds: 60,
                max_context_events: 30,
                max_context_chars: 12000,
                cache_ttl_seconds: 60,
                allow_external_calls: false,
                ollama: Some(OllamaConfig {
                    base_url: "http://127.0.0.1:11434/v1".to_string(),
                    model: "gemma4:e2b".to_string(),
                }),
                openai: None,
            },
            // Telegram is disabled by default — requires explicit configuration
            telegram: None,
        }
    }
}

impl Config {
    /// Loads configuration from a TOML file.
    /// If the file missing, it writes the default config to that path.
    pub async fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            let default_config = Self::default();
            let toml_str = toml::to_string_pretty(&default_config).map_err(|e| e.to_string())?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).await.map_err(|e| e.to_string())?;
            }
            fs::write(path, toml_str).await.map_err(|e| e.to_string())?;
            info!("Created default config file at {:?}", path);
            return Ok(default_config);
        }

        let content = fs::read_to_string(path).await.map_err(|e| e.to_string())?;
        let config: Config = toml::from_str(&content).map_err(|e| e.to_string())?;
        Ok(config)
    }

    /// Resolves secrets that might be stored in environment variables.
    /// If the string starts with "env:", it looks up the rest of the string as a variable name.
    /// Otherwise, it returns the string as-is.
    pub fn resolve_secret(val: &str) -> String {
        if val.starts_with("env:") {
            let var_name = val.trim_start_matches("env:");
            std::env::var(var_name).unwrap_or_default()
        } else {
            val.to_string()
        }
    }

    /// Saves the current configuration to the specified TOML file.
    pub async fn save(&self, path: &Path) -> Result<(), String> {
        let toml_str = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, toml_str).await.map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// Returns the standard path for the config file: ~/.machina-watch/config.toml
pub fn get_default_config_path() -> PathBuf {
    let mut path = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    path.push(".machina-watch");
    path.push("config.toml");
    path
}
