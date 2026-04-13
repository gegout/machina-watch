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

/// The full status payload returned to the Web UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MachineStatus {
    /// String describing the active model/provider chain
    pub active_ai_provider: String,
    /// The sequence of providers used for fallback (e.g. ["Ollama (gemma4:e2b)", "OpenAI (gpt-4o)", "Local Rules"])
    pub provider_chain: Vec<String>,
    /// How often the daemon scans
    pub current_scan_interval_sec: u64,
    /// Uptime in seconds
    pub daemon_uptime_sec: u64,
    /// The most recent system data
    pub latest_snapshot: Option<Snapshot>,
    /// All currently active alerts/insights
    pub active_insights: Vec<Insight>,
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
