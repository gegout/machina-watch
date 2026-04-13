// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · logs.rs                                                │
// │                                                                         │
// │  Logging subsystem initialisation.                                      │
// │  Configures a dual-sink tracing subscriber:                             │
// │    • Stdout  — coloured output for real-time monitoring                 │
// │    • Daily rolling file under ~/.machina-watch/logs/ for audit trails   │
// └─────────────────────────────────────────────────────────────────────────┘

use std::path::PathBuf;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::fmt::writer::MakeWriterExt;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Initializes the application's logging subsystem.
/// It sets up a dual-output system:
/// 1. Console (Standard Output) for real-time monitoring.
/// 2. Rolling File Appender for persistent audits and debugging.
pub fn init_logging(base_path: &std::path::Path, log_level: &str) {
    let mut log_dir = PathBuf::from(base_path);
    log_dir.push("logs");
    
    // Ensure the log directory (~/.machina-watch/logs) exists
    let _ = std::fs::create_dir_all(&log_dir);

    // Setup rolling files: a new file is created daily, and old ones are kept for audit.
    let file_appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("machina-watch")
        .filename_suffix("log")
        .build(log_dir)
        .expect("Failed to initialize rolling file appender");

    // Define the logging filter based on config (info, debug, warn, etc.)
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(log_level));

    // Configure the formatter: includes timestamps, thread info, and file/line numbers for developers.
    let fmt_layer = tracing_subscriber::fmt::layer()
        .with_target(true)
        .with_thread_ids(true)
        .with_thread_names(true)
        .with_file(true)
        .with_line_number(true)
        // Combine the file appender and stdout
        .with_writer(file_appender.and(std::io::stdout));

    // Initialize the global tracing registry
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(fmt_layer)
        .try_init();
}
