// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · types.rs                                               │
// │                                                                         │
// │  Shared, serialisable data-types used across the entire application.    │
// │  All types derive Serialize + Deserialize so they can be:               │
// │    • Returned as JSON by the REST API                                   │
// │    • Stored in the in-memory state ring-buffer                          │
// │    • Passed between async tasks without copying large payloads          │
// └─────────────────────────────────────────────────────────────────────────┘

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Basic information about a single system process.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessSummary {
    pub pid: u32,
    pub name: String,
    pub cpu_usage: f32,
    pub memory_bytes: u64,
    pub virtual_memory_bytes: u64,
    pub disk_read_bytes: u64,
    pub disk_written_bytes: u64,
}

/// Information about a disk partition or mount point.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskSummary {
    pub mount_point: String,
    pub available_bytes: u64,
    pub total_bytes: u64,
    pub usage_percent: f32,
}

/// A comprehensive point-in-time record of system metrics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub timestamp: DateTime<Utc>,
    pub cpu_global_usage: f32,
    pub load_avg_1m: f64,
    pub load_avg_5m: f64,
    pub memory_total: u64,
    pub memory_used: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    pub process_count: usize,
    pub top_cpu_processes: Vec<ProcessSummary>,
    pub top_mem_processes: Vec<ProcessSummary>,
    pub top_disk_processes: Vec<ProcessSummary>,
    pub top_swap_processes: Vec<ProcessSummary>,
    pub disks: Vec<DiskSummary>,
    pub recent_errors: Vec<String>,
    pub system_info: std::collections::HashMap<String, String>,
}

/// A derived conclusion or alert calculated from system snapshots.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Insight {
    /// e.g., "Memory", "CPU", "Disk"
    pub category: String,
    /// A short summary of the finding
    pub summary: String,
    /// Data grounding the finding (raw metrics)
    pub evidence: String,
    /// What the user should do next
    pub suggested_action: String,
    /// How urgent this insight is
    pub severity: InsightSeverity,
}

/// Urgency levels for insights.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum InsightSeverity {
    /// Informational only
    Info,
    /// Something might be wrong
    Warning,
    /// Immediate action required
    Critical,
}

/// Live status of the Telegram bot interface.
/// Included in every /api/status response so the web UI can display it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramStatus {
    /// Whether Telegram is configured and enabled in config
    pub enabled: bool,
    /// Whether the last poll to the Telegram API succeeded
    pub connected: bool,
    /// Total messages received from Telegram since daemon start
    pub messages_received: u64,
    /// Total replies sent back to Telegram since daemon start
    pub messages_sent: u64,
    /// Timestamp of the last received message, or null
    pub last_received_at: Option<DateTime<Utc>>,
    /// Timestamp of the last sent reply, or null
    pub last_sent_at: Option<DateTime<Utc>>,
    /// Description of the last Telegram API error, or null if healthy
    pub last_error: Option<String>,
}

impl Default for TelegramStatus {
    fn default() -> Self {
        Self {
            enabled: false,
            connected: false,
            messages_received: 0,
            messages_sent: 0,
            last_received_at: None,
            last_sent_at: None,
            last_error: None,
        }
    }
}

/// The full status payload returned to the Web UI on every /api/status poll.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MachineStatus {
    /// String describing the active model/provider chain
    pub active_ai_provider: String,
    /// The sequence of providers used for fallback resolution
    pub provider_chain: Vec<String>,
    /// How often the daemon scans (seconds)
    pub current_scan_interval_sec: u64,
    /// Daemon uptime in seconds
    pub daemon_uptime_sec: u64,
    /// The most recent system data snapshot
    pub latest_snapshot: Option<Snapshot>,
    /// All currently active alerts/insights
    pub active_insights: Vec<Insight>,
    /// Live Telegram bot connection status and counters
    pub telegram: TelegramStatus,
    /// Recent chat activity across all channels (Web & Telegram)
    pub chat_history: Vec<ChatMessage>,
}

/// A single message in the shared chat history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    /// When the message was sent/received
    pub timestamp: DateTime<Utc>,
    /// The message content
    pub text: String,
    /// True if sent by a human user, false if generated by the AI agent
    pub is_user: bool,
    /// The communication channel (e.g., "Web UI", "Telegram (@username)")
    pub channel: String,
    /// For agent replies, which AI provider generated the text (e.g., "Ollama (phi:latest)")
    pub provider: Option<String>,
}

/// The response from an AI query.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnswerResponse {
    /// The actual text answer
    pub text: String,
    /// Attribution: Who answered the question?
    pub source: ProviderSource,
}

/// Identifiers for which tool or LLM generated a response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProviderSource {
    /// Hardcoded rule engine
    LocalRules,
    /// Local Ollama instance (contains model name)
    Ollama(String),
    /// Remote OpenAI instance (contains model name)
    OpenAI(String),
}
