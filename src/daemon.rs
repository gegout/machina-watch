// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · daemon.rs                                              │
// │                                                                         │
// │  Background async tasks that keep the daemon alive:                     │
// │    • run_scan_loop        — collects metrics every N seconds            │
// │    • run_config_reload_loop — hot-reloads config.toml without restart   │
// └─────────────────────────────────────────────────────────────────────────┘

use crate::config::Config;
use crate::insights::InsightEngine;
use crate::scanner::Scanner;
use crate::state::AppState;
use std::sync::Arc;
use tokio::time::{sleep, Duration};
use tracing::warn;

/// Background task that periodically gathers system metrics.
/// This is the core "pulse" of the application.
pub async fn run_scan_loop(app_state: Arc<AppState>) {
    let mut scanner = Scanner::new();

    loop {
        // 1. Get current configuration to check scan frequency
        let config = app_state.config.read().await.clone();
        let scan_interval = Duration::from_secs(config.scan_interval_seconds.max(1));

        // 2. Perform the physical system scan (CPU, RAM, Top Processes, Logs)
        let snapshot = scanner.scan(&config).await;
        
        // 3. Analyze the snapshot using deterministic rules to generate insights
        let insights = InsightEngine::analyze(&snapshot, &config);
        
        // 4. Feed the new snapshot and insights into the global state manager
        app_state.add_snapshot(snapshot).await;
        app_state.update_insights(insights).await;

        // 5. Wait for the next interval
        sleep(scan_interval).await;
    }
}

/// Background task that monitors the configuration file for changes.
/// This allows "hot-reloading" settings without restarting the daemon.
pub async fn run_config_reload_loop(app_state: Arc<AppState>, config_path: std::path::PathBuf) {
    loop {
        // Check reload interval from current config
        let reload_interval = {
            let cfg = app_state.config.read().await;
            Duration::from_secs(cfg.config_reload_interval_seconds.max(1))
        };
        
        sleep(reload_interval).await;

        // Attempt to reload the config from disk
        match Config::load(&config_path).await {
            Ok(new_config) => {
                // If the config has changed, update the global app state
                app_state.update_config(new_config).await;
            }
            Err(e) => {
                // Log but don't crash if the new config is invalid (e.g. user made typo)
                warn!("Failed to reload config: {}", e);
            }
        }
    }
}
