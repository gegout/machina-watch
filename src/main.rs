// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · main.rs                                                │
// │                                                                         │
// │  Application entry point.                                               │
// │  Responsibilities:                                                      │
// │    • Load configuration from ~/.machina-watch/config.toml               │
// │    • Initialise the tracing/logging subsystem                           │
// │    • Spawn the background scan loop (daemon::run_scan_loop)             │
// │    • Spawn the config hot-reload loop (daemon::run_config_reload_loop)  │
// │    • Start the Axum HTTP server (web UI + JSON API)                     │
// └─────────────────────────────────────────────────────────────────────────┘

// Import project modules
mod ai;
mod authz;
mod chat_api;
mod chat_router;
mod config;
mod daemon;
mod insights;
mod logs;
mod scanner;
mod state;
mod telegram;
mod telegram_utils;
mod types;
mod web_ui;

use crate::ai::AiProvider;
use crate::config::Config;
use crate::state::AppState;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::{error, info};

/// Entry point of the Machina-Watch application.
/// It initializes the configuration, logging, shared state, and starts the background loops
/// as well as the web server for the chat interface.
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Resolve the path to the configuration file (~/.machina-watch/config.toml)
    let config_path = config::get_default_config_path();
    
    // 2. Load the configuration from the file system. 
    // If the file doesn't exist, it will create a default one.
    let config = Config::load(&config_path).await.unwrap_or_else(|e| {
        eprintln!("Failed to load config, using default: {}", e);
        Config::default()
    });

    // 3. Initialize the logging system (writes to files and console)
    let base_path = config_path.parent().unwrap().to_path_buf();
    logs::init_logging(&base_path, &config.log_level);

    info!("Starting machina-watch daemon...");
    
    let port = config.port;

    // 4. Initialize shared Application State (holds snapshots, insights, and config)
    // Wrap in Arc for safe sharing across multiple threads and async tasks.
    let app_state = AppState::new(config);
    
    // 5. Initialize the AI Provider responsible for talking to Ollama or OpenAI
    let ai_provider = Arc::new(AiProvider::new());

    // 6. Create the state package required by the Web API handlers
    let api_state = chat_api::ApiState {
        app_state: app_state.clone(),
        ai: ai_provider.clone(),   // clone here so ai_provider stays available for Telegram
        config_path: config_path.clone(),
    };

    // 7. Setup the Axum router for the web UI and JSON API endpoints
    let router = chat_api::create_router(api_state);

    // 8. Spawn the Background Scan Loop
    // This loop periodically scans system metrics (CPU, RAM, Processes)
    let scan_state = app_state.clone();
    tokio::spawn(async move {
        daemon::run_scan_loop(scan_state).await;
    });

    // 9. Spawn the Configuration Reload Loop
    // This watches the config.toml file and reloads it dynamically when changed
    let reload_state = app_state.clone();
    let reload_path = config_path.clone();
    tokio::spawn(async move {
        daemon::run_config_reload_loop(reload_state, reload_path).await;
    });

    // 10. Spawn the Telegram Bot loop (if configured and enabled)
    // Runs as an independent async task — web UI keeps working even if Telegram fails.
    {
        let tg_cfg = app_state.config.read().await.telegram.clone();
        if let Some(cfg) = tg_cfg {
            if cfg.enabled {
                let tg_state = app_state.clone();
                let tg_ai    = ai_provider.clone();
                tokio::spawn(async move {
                    telegram::run_telegram_loop(cfg, tg_state, tg_ai).await;
                });
                info!("Telegram bot task spawned");
            } else {
                info!("Telegram: disabled in config, skipping");
            }
        }
    }

    // 11. Start the Web Server
    // The UI will be available at http://127.0.0.1:8765 (by default)
    let addr = format!("127.0.0.1:{}", port);
    info!("Starting local web UI on http://{}", addr);

    let listener = TcpListener::bind(&addr).await?;
    if let Err(e) = axum::serve(listener, router).await {
        error!("Web server error: {}", e);
    }

    Ok(())
}
