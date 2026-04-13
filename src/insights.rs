// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · insights.rs                                            │
// │                                                                         │
// │  Deterministic rule engine.  Turns raw Snapshots into human-readable    │
// │  Insights without requiring an LLM.                                     │
// │                                                                         │
// │  Rules checked per scan cycle:                                          │
// │    1. Memory usage  > memory_warning_threshold_percent                  │
// │    2. Swap usage    > swap_warning_threshold_percent                    │
// │    3. Load average  > 1.5 × CPU core count                             │
// │    4. Disk usage    > disk_warning_threshold_percent (per mount)        │
// │    5. Recent critical log errors from journalctl                        │
// │    6. Single process consuming > 80 % CPU                              │
// └─────────────────────────────────────────────────────────────────────────┘

use crate::config::Config;
use crate::types::{Insight, InsightSeverity, Snapshot};

/// The Engine responsible for deriving high-level information from raw system metrics.
/// It uses deterministic rules (thresholds) to identify potential issues.
pub struct InsightEngine;

impl InsightEngine {
    /// Analyzes a system Snapshot against the user's defined configuration.
    /// Returns a list of "Insights" (warnings, info, or critical alerts).
    pub fn analyze(snapshot: &Snapshot, config: &Config) -> Vec<Insight> {
        let mut insights = Vec::new();

        // 1. MEMORY ANALYSIS
        // Calculate usage percentage
        let mem_percent = (snapshot.memory_used as f64 / snapshot.memory_total.max(1) as f64 * 100.0) as f32;
        if mem_percent > config.memory_warning_threshold_percent {
            insights.push(Insight {
                category: "Memory".to_string(),
                summary: format!("High memory usage: {:.1}%", mem_percent),
                evidence: "System memory is nearing capacity.".to_string(),
                suggested_action: "Check top memory consumers and consider closing demanding applications.".to_string(),
                severity: InsightSeverity::Warning,
            });
        }

        // 2. SWAP ANALYSIS
        // Check if the system is relying heavily on disk-based virtual memory (slows down everything)
        let swap_percent = if snapshot.swap_total > 0 {
            (snapshot.swap_used as f64 / snapshot.swap_total as f64 * 100.0) as f32
        } else {
            0.0
        };
        if swap_percent > config.swap_warning_threshold_percent {
            insights.push(Insight {
                category: "Swap".to_string(),
                summary: format!("High swap usage: {:.1}%", swap_percent),
                evidence: "The system is actively paging to disk, which significantly degrades performance.".to_string(),
                suggested_action: "Free up memory to reduce reliance on swap.".to_string(),
                severity: InsightSeverity::Warning,
            });
        }

        // 3. LOAD AVERAGE ANALYSIS
        // Check if the number of processes waiting for execution is significantly higher than the number of CPU cores.
        let num_cores = num_cpus::get() as f64;
        if snapshot.load_avg_1m > num_cores * 1.5 {
            insights.push(Insight {
                category: "CPU / Load".to_string(),
                summary: format!("High system load: {:.2}", snapshot.load_avg_1m),
                evidence: format!("The 1-minute load average ({:.2}) exceeds 1.5x the core count ({}).", snapshot.load_avg_1m, num_cores),
                suggested_action: "Review the top CPU consuming processes. If CPU usage is low but load is high, there may be I/O wait issues.".to_string(),
                severity: InsightSeverity::Warning,
            });
        }

        // 4. DISK USAGE ANALYSIS
        // Iterates through all mounted drives and checks if they are nearly full.
        for disk in &snapshot.disks {
            if disk.usage_percent > config.disk_warning_threshold_percent {
                insights.push(Insight {
                    category: "Disk".to_string(),
                    summary: format!("Disk nearly full: {}", disk.mount_point),
                    evidence: format!("{} is at {:.1}% capacity.", disk.mount_point, disk.usage_percent),
                    suggested_action: "Free up disk space to prevent system instability.".to_string(),
                    severity: if disk.usage_percent > 95.0 { InsightSeverity::Critical } else { InsightSeverity::Warning },
                });
            }
        }

        // 5. LOG ERROR ANALYSIS
        // Since we are now auditing 'journalctl -p 3' (Critical+), any findings are high priority.
        if !snapshot.recent_errors.is_empty() {
            insights.push(Insight {
                category: "Logs".to_string(),
                summary: format!("{} CRITICAL system errors detected", snapshot.recent_errors.len()),
                evidence: snapshot.recent_errors.iter().take(3).cloned().collect::<Vec<_>>().join(" | "),
                suggested_action: "Review the system journal immediately or ask the AI to troubleshoot these faults.".to_string(),
                severity: InsightSeverity::Critical,
            });
        }

        // 6. SINGLE-PROCESS ANOMALY ANALYSIS
        // Identify if a single specific application is hogging system resources.
        if let Some(top_cpu) = snapshot.top_cpu_processes.first() {
            if top_cpu.cpu_usage > 80.0 {
                insights.push(Insight {
                    category: "Process".to_string(),
                    summary: format!("Heavy CPU usage by {}", top_cpu.name),
                    evidence: format!("Process {} (PID {}) is consuming {:.1}% CPU.", top_cpu.name, top_cpu.pid, top_cpu.cpu_usage),
                    suggested_action: "Consider terminating or profiling the process if this is unexpected.".to_string(),
                    severity: InsightSeverity::Info,
                });
            }
        }

        // 7. DEFAULT HEALTH STATUS
        // If no issues were found, provide positive reinforcement.
        if insights.is_empty() {
            insights.push(Insight {
                category: "Health".to_string(),
                summary: "System looks healthy".to_string(),
                evidence: "Resource usages are within configured bounds, and no recent error logs were found.".to_string(),
                suggested_action: "No action required.".to_string(),
                severity: InsightSeverity::Info,
            });
        }

        // Sort highlights: Critical first, followed by Warning, then Info.
        insights.sort_by(|a, b| b.severity.cmp(&a.severity));
        insights
    }
}
