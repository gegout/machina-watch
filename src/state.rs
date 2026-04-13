// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · state.rs                                               │
// │                                                                         │
// │  Global shared state — the single source of truth for all runtime data. │
// │  Uses Tokio RwLocks (async-safe read-write locks) so the web server     │
// │  and the scanner can both access the data concurrently:                 │
// │    • Many readers (HTTP requests) can hold the lock simultaneously      │
// │    • A single writer (scanner / hot-reload) gains exclusive access      │
// └─────────────────────────────────────────────────────────────────────────┘

use crate::config::Config;
use crate::types::{Insight, Snapshot};
use chrono::{DateTime, Utc};
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::info;

/// The central data hub of the application.
/// It uses thread-safe RwLocks (Read-Write Locks) to allow concurrent access
/// from the background scanner and the web server.
pub struct AppState {
    /// The current application configuration
    pub config: RwLock<Config>,
    /// When the daemon was started (used for uptime calculation)
    pub start_time: DateTime<Utc>,
    /// A double-ended queue of historical snapshots for trend analysis
    pub snapshots: RwLock<VecDeque<Snapshot>>,
    /// The most recently derived system insights (warnings, healthy status, etc.)
    pub insights: RwLock<Vec<Insight>>,
}

impl AppState {
    /// Creates a new AppState wrapped in an Arc for easy sharing across async tasks.
    pub fn new(config: Config) -> Arc<Self> {
        Arc::new(Self {
            config: RwLock::new(config),
            start_time: Utc::now(),
            snapshots: RwLock::new(VecDeque::new()),
            insights: RwLock::new(Vec::new()),
        })
    }

    /// Appends a new system snapshot to the history and prunes old data.
    pub async fn add_snapshot(&self, snapshot: Snapshot) {
        // Calculate how many snapshots we should keep based on retention settings
        let max_snapshots = self.config.read().await.state_retention_minutes as usize * 60 / self.config.read().await.scan_interval_seconds.max(1) as usize;
        let mut snaps = self.snapshots.write().await;
        snaps.push_back(snapshot);
        
        // Remove oldest entries if we exceed the limit
        while snaps.len() > max_snapshots.max(10) {
            snaps.pop_front();
        }
    }

    /// Returns a copy of the most recent system data.
    pub async fn get_latest_snapshot(&self) -> Option<Snapshot> {
        self.snapshots.read().await.back().cloned()
    }

    /// Returns the N most recent snapshots in newest-first order.
    /// Used by the Telegram /changes command to compute metric deltas.
    pub async fn get_recent_snapshots(&self, n: usize) -> Vec<Snapshot> {
        self.snapshots.read().await.iter().rev().take(n).cloned().collect()
    }

    /// Replaces the current set of system insights with fresh ones.
    pub async fn update_insights(&self, new_insights: Vec<Insight>) {
        let mut insights = self.insights.write().await;
        *insights = new_insights;
    }

    /// Returns a list of all current system insights.
    pub async fn get_insights(&self) -> Vec<Insight> {
        self.insights.read().await.clone()
    }

    /// Updates the global configuration. 
    /// Used by the hot-reloading loop.
    pub async fn update_config(&self, new_config: Config) {
        let mut config = self.config.write().await;
        if *config != new_config {
            info!("Configuration changed and reloaded: {:#?}", new_config);
            *config = new_config;
        }
    }
}
