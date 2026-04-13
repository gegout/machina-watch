// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · scanner.rs                                             │
// │                                                                         │
// │  OS metric collector.  Runs once per scan cycle and produces a          │
// │  Snapshot that is stored in AppState for analysis.                      │
// │                                                                         │
// │  Data sources:                                                          │
// │    • sysinfo crate          — CPU, RAM, Swap, Process lists             │
// │    • tokio::process::Command — df, lsblk, journalctl, swapon, du …      │
// │    • /proc/<pid>/status     — per-process swap consumption              │
// │    • journalctl -p 3 -xb    — kernel/service critical error log audit   │
// └─────────────────────────────────────────────────────────────────────────┘

use crate::config::Config;
use crate::types::{DiskSummary, ProcessSummary, Snapshot};
use chrono::Utc;
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, ProcessRefreshKind, System};
use tokio::process::Command;

/// The Scanner component is responsible for retrieving raw metrics from the OS.
/// It uses the `sysinfo` crate for hardware and process data, 
/// and `journalctl` for linux system logs.
pub struct Scanner {
    system: System,
    disks: Disks,
    last_log_audit: Option<chrono::DateTime<Utc>>,
    current_errors: Vec<String>,
}

impl Scanner {
    /// Initializes the scanner with specific refresh settings to minimize CPU overhead.
    pub fn new() -> Self {
        Self {
            system: System::new_with_specifics(
                sysinfo::RefreshKind::new()
                    .with_cpu(CpuRefreshKind::everything())
                    .with_memory(MemoryRefreshKind::everything())
                    .with_processes(ProcessRefreshKind::everything().with_cpu()),
            ),
            disks: Disks::new_with_refreshed_list(),
            last_log_audit: None,
            current_errors: Vec::new(),
        }
    }

    /// Performs a full scan of the system state.
    /// This retrieves CPU, Memory, Swap, Process lists, Disk usage, and Error logs.
    pub async fn scan(&mut self, config: &Config) -> Snapshot {
        // 1. Refresh internal data buffers from the OS
        self.system.refresh_cpu_specifics(CpuRefreshKind::new().with_cpu_usage());
        self.system.refresh_memory();
        self.system.refresh_processes_specifics(ProcessRefreshKind::new().with_cpu().with_memory());
        self.disks.refresh_list();
        self.disks.refresh();

        // 2. Extract global metrics
        let cpu_global_usage = self.system.global_cpu_info().cpu_usage();
        let load_avg_1m = System::load_average().one;
        let load_avg_5m = System::load_average().five;
        let memory_total = self.system.total_memory();
        let memory_used = self.system.used_memory();
        let swap_total = self.system.total_swap();
        let swap_used = self.system.used_swap();
        let process_count = self.system.processes().len();

        // 3. Process the list of active applications
        let mut processes: Vec<_> = self.system.processes().values().collect();
        
        // Sort by CPU usage to find heavy hitters
        processes.sort_by(|a, b| b.cpu_usage().partial_cmp(&a.cpu_usage()).unwrap_or(std::cmp::Ordering::Equal));
        let top_cpu_processes: Vec<ProcessSummary> = processes.iter()
            .take(config.top_n_processes)
            .map(|p| ProcessSummary {
                pid: p.pid().as_u32(),
                name: p.name().to_string(),
                cpu_usage: p.cpu_usage(),
                memory_bytes: p.memory(),
                virtual_memory_bytes: p.virtual_memory(),
                disk_read_bytes: p.disk_usage().total_read_bytes,
                disk_written_bytes: p.disk_usage().total_written_bytes,
            })
            .collect();

        // Sort by RAM usage to identify memory leaks or heavy apps
        processes.sort_by(|a, b| b.memory().cmp(&a.memory()));
        let top_mem_processes: Vec<ProcessSummary> = processes.iter()
            .take(config.top_n_processes)
            .map(|p| ProcessSummary {
                pid: p.pid().as_u32(),
                name: p.name().to_string(),
                cpu_usage: p.cpu_usage(),
                memory_bytes: p.memory(),
                virtual_memory_bytes: p.virtual_memory(),
                disk_read_bytes: p.disk_usage().total_read_bytes,
                disk_written_bytes: p.disk_usage().total_written_bytes,
            })
            .collect();

        // Sort by Swap (Estimated as Virtual - Physical memory)
        processes.sort_by(|a, b| (b.virtual_memory().saturating_sub(b.memory())).cmp(&(a.virtual_memory().saturating_sub(a.memory()))));
        let top_swap_processes: Vec<ProcessSummary> = processes.iter()
            .take(config.top_n_processes)
            .map(|p| ProcessSummary {
                pid: p.pid().as_u32(),
                name: p.name().to_string(),
                cpu_usage: p.cpu_usage(),
                memory_bytes: p.memory(),
                virtual_memory_bytes: p.virtual_memory(),
                disk_read_bytes: p.disk_usage().total_read_bytes,
                disk_written_bytes: p.disk_usage().total_written_bytes,
            })
            .collect();

        // Sort by Disk I/O (Read + Written)
        processes.sort_by(|a, b| (b.disk_usage().total_read_bytes + b.disk_usage().total_written_bytes).cmp(&(a.disk_usage().total_read_bytes + a.disk_usage().total_written_bytes)));
        let top_disk_processes: Vec<ProcessSummary> = processes.iter()
            .take(config.top_n_processes)
            .map(|p| ProcessSummary {
                pid: p.pid().as_u32(),
                name: p.name().to_string(),
                cpu_usage: p.cpu_usage(),
                memory_bytes: p.memory(),
                virtual_memory_bytes: p.virtual_memory(),
                disk_read_bytes: p.disk_usage().total_read_bytes,
                disk_written_bytes: p.disk_usage().total_written_bytes,
            })
            .collect();

        // 4. Summarize disk consumption
        let disk_summaries: Vec<DiskSummary> = self.disks.iter()
            .map(|d| {
                let usage_percent = if d.total_space() > 0 {
                    ((d.total_space() - d.available_space()) as f64 / d.total_space() as f64 * 100.0) as f32
                } else {
                    0.0
                };
                DiskSummary {
                    mount_point: d.mount_point().to_string_lossy().to_string(),
                    available_bytes: d.available_space(),
                    total_bytes: d.total_space(),
                    usage_percent,
                }
            }).collect();

        // 5. Fetch recent system logs (Critical Errors: -p 3 -xb)
        let now = Utc::now();
        let should_audit = match self.last_log_audit {
            Some(last) => (now - last).num_seconds() >= config.log_check_interval_seconds as i64,
            None => true,
        };

        if config.enable_system_logs && should_audit {
            self.last_log_audit = Some(now);
            let mut new_errors = Vec::new();
            match Command::new("journalctl")
                .args(&["-p", "3", "-xb", "-n", "20", "--no-pager"])
                .output()
                .await {
                Ok(output) if output.status.success() => {
                    let log_str = String::from_utf8_lossy(&output.stdout);
                    for line in log_str.lines() {
                        let trimmed = line.trim();
                        if !trimmed.is_empty() {
                            new_errors.push(trimmed.to_string());
                        }
                    }
                    self.current_errors = new_errors;
                }
                _ => {}
            }
        }

        // 6. Package everything into a historical Snapshot
        Snapshot {
            timestamp: now,
            cpu_global_usage,
            load_avg_1m,
            load_avg_5m,
            memory_total,
            memory_used,
            swap_total,
            swap_used,
            process_count,
            top_cpu_processes,
            top_mem_processes,
            top_disk_processes,
            top_swap_processes,
            disks: disk_summaries,
            recent_errors: self.current_errors.clone(),
            system_info: self.collect_system_info().await,
        }
    }

    /// Helper to collect rich system metadata using CLI tools.
    async fn collect_system_info(&self) -> std::collections::HashMap<String, String> {
        let mut info = std::collections::HashMap::new();
        
        // Storage details
        info.insert("df".to_string(),    self.run_cmd("df",    &["-h"]).await);
        info.insert("lsblk".to_string(), self.run_cmd("lsblk", &[]).await);

        // Journal / log disk consumption
        info.insert("journal_disk_usage".to_string(),
            self.run_cmd("journalctl", &["--disk-usage"]).await);

        // Log & core-dump directory sizes (top-level, max-depth 1 to stay fast)
        info.insert("var_log_size".to_string(),
            self.run_cmd("du", &["-sh", "--max-depth=1", "/var/log"]).await);
        info.insert("coredump_size".to_string(),
            self.run_cmd("du", &["-sh", "/var/lib/systemd/coredump"]).await);

        // Swap devices
        info.insert("swapon".to_string(),
            self.run_cmd("swapon", &["--show"]).await);

        // Per-process swap consumption (top 20), read directly from /proc/<pid>/status
        info.insert("top_swap_by_process".to_string(),
            self.run_shell(
                r#"for p in /proc/[0-9]*; do \
  pid=${p#/proc/}; \
  awk -v pid="$pid" '\
    $1=="Name:"{name=$2}\
    $1=="VmSwap:"{swap=$2}\
    END{if(swap>0) print pid,name,swap "kB"}\
  ' "$p/status" 2>/dev/null; \
done | sort -k3 -nr | head -n 20"#
            ).await);
        
        // Resource details
        info.insert("uptime".to_string(), self.run_cmd("uptime", &[]).await);
        info.insert("free".to_string(),   self.run_cmd("free",   &["-h"]).await);
        
        // Networking & Identity
        info.insert("network_listeners".to_string(), self.run_cmd("ss",   &["-tulpn"]).await);
        info.insert("net_interfaces".to_string(),    self.run_cmd("ip",   &["-brief", "addr"]).await);
        info.insert("kernel".to_string(),            self.run_cmd("uname",&["-a"]).await);
        
        // Users & History
        info.insert("users_active".to_string(),  self.run_cmd("who",  &["-a"]).await);
        info.insert("recent_logins".to_string(), self.run_cmd("last", &["-n", "5"]).await);
        
        // Service health
        info.insert("failed_services".to_string(),
            self.run_cmd("systemctl", &["--failed", "--no-pager", "--no-legend"]).await);
        
        info
    }

    async fn run_cmd(&self, cmd: &str, args: &[&str]) -> String {
        match Command::new(cmd).args(args).output().await {
            Ok(o) if o.status.success() => {
                String::from_utf8_lossy(&o.stdout).trim().to_string()
            }
            _ => "Unavailable".to_string(),
        }
    }

    /// Runs an arbitrary bash one-liner and returns stdout, or "Unavailable" on error.
    async fn run_shell(&self, script: &str) -> String {
        match Command::new("bash").arg("-c").arg(script).output().await {
            Ok(o) if !o.stdout.is_empty() => {
                String::from_utf8_lossy(&o.stdout).trim().to_string()
            }
            _ => "Unavailable".to_string(),
        }
    }
}
