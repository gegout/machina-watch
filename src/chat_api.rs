// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · chat_api.rs                                            │
// │                                                                         │
// │  Axum HTTP router and all JSON API handler functions.                   │
// │                                                                         │
// │  Routes:                                                                │
// │    GET  /               → serve_ui  (static SPA)                        │
// │    GET  /api/status     → system metrics + insights snapshot             │
// │    POST /api/chat       → forward question to AI provider               │
// │    GET  /api/config     → read current config                           │
// │    POST /api/config     → write + hot-apply updated config              │
// │    POST /api/models/ollama  → list locally installed Ollama models      │
// │    POST /api/models/openai → list available OpenAI models               │
// └─────────────────────────────────────────────────────────────────────────┘

use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use std::sync::Arc;
use crate::{ai::AiProvider, state::AppState, types::{AnswerResponse, MachineStatus}, config::Config};
use std::path::PathBuf;

/// Shared state available to all API route handlers.
#[derive(Clone)]
pub struct ApiState {
    /// Reference to the global application state (metrics, insights)
    pub app_state: Arc<AppState>,
    /// Reference to the AI provider engine
    pub ai: Arc<AiProvider>,
    /// Path to the configuration file for saving updates
    pub config_path: PathBuf,
}

/// Structure of the incoming JSON request for the /api/chat endpoint.
#[derive(Deserialize)]
pub struct ChatRequest {
    /// The natural language question asked by the user
    pub question: String,
}

/// Configures and returns the Axum router with all web and API routes.
pub fn create_router(api_state: ApiState) -> Router {
    Router::new()
        // Serve the static HTML UI
        .route("/", get(crate::web_ui::serve_ui))
        // API endpoint to get current daemon and system status
        .route("/api/status", get(get_status))
        // API endpoint to perform AI chat analysis
        .route("/api/chat", post(chat))
        // API endpoints to manage configuration
        .route("/api/config", get(get_config).post(update_config))
        // API endpoints to fetch available models
        .route("/api/models/ollama", post(list_ollama_models))
        .route("/api/models/openai", post(list_openai_models))
        // Inject the shared state into the handlers
        .with_state(api_state)
}

#[derive(Deserialize)]
struct ModelListQuery {
    base_url: String,
    api_key: Option<String>,
}

async fn list_ollama_models(
    State(state): State<ApiState>,
    Json(payload): Json<ModelListQuery>,
) -> Result<Json<Vec<String>>, (axum::http::StatusCode, String)> {
    match state.ai.list_ollama_models(&payload.base_url).await {
        Ok(m) => Ok(Json(m)),
        Err(e) => Err((axum::http::StatusCode::BAD_GATEWAY, e.to_string())),
    }
}

async fn list_openai_models(
    State(state): State<ApiState>,
    Json(payload): Json<ModelListQuery>,
) -> Result<Json<Vec<String>>, (axum::http::StatusCode, String)> {
    let key = payload.api_key.unwrap_or_default();
    let resolved_key = Config::resolve_secret(&key);
    match state.ai.list_remote_models(&payload.base_url, &resolved_key).await {
        Ok(m) => Ok(Json(m)),
        Err(e) => Err((axum::http::StatusCode::BAD_GATEWAY, e.to_string())),
    }
}

/// Handler for GET /api/config. Returns the current active configuration.
async fn get_config(State(state): State<ApiState>) -> Json<Config> {
    let config = state.app_state.config.read().await;
    Json(config.clone())
}

/// Handler for POST /api/config. Updates the configuration in memory and on disk.
async fn update_config(
    State(state): State<ApiState>,
    Json(new_config): Json<Config>,
) -> Result<Json<Config>, (axum::http::StatusCode, String)> {
    // 1. Save to disk
    if let Err(e) = new_config.save(&state.config_path).await {
        return Err((axum::http::StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to save config: {}", e)));
    }

    // 2. Update in-memory app state
    state.app_state.update_config(new_config.clone()).await;
    
    Ok(Json(new_config))
}


/// Handler for GET /api/status.
/// Returns a JSON objects containing uptime, AI configuration, and the latest system snapshots.
async fn get_status(State(state): State<ApiState>) -> Json<MachineStatus> {
    let now = chrono::Utc::now();
    let uptime = (now - state.app_state.start_time).num_seconds().max(0) as u64;
    
    // Read current config to determine active AI provider string
    let config = state.app_state.config.read().await;
    let mut provider_chain = Vec::new();
    let provider = if config.ai.enabled {
        // Construct the cascade logic
        if config.ai.try_openai_first {
            if let Some(oa) = &config.ai.openai {
                provider_chain.push(format!("OpenAI ({})", oa.model));
            }
            if let Some(ol) = &config.ai.ollama {
                provider_chain.push(format!("Ollama ({})", ol.model));
            }
        } else {
            if let Some(ol) = &config.ai.ollama {
                provider_chain.push(format!("Ollama ({})", ol.model));
            }
            if let Some(oa) = &config.ai.openai {
                provider_chain.push(format!("OpenAI ({})", oa.model));
            }
        }
        provider_chain.push("Local Rules".to_string());
        provider_chain.join(" -> ")
    } else {
        provider_chain.push("Local Rules".to_string());
        "Disabled (Local Rules Only)".to_string()
    };
    
    let current_scan_interval_sec = config.scan_interval_seconds;
    drop(config); // Release read lock
    
    // Fetch latest data from the state manager
    let latest_snapshot = state.app_state.get_latest_snapshot().await;
    let active_insights = state.app_state.get_insights().await;
    let telegram        = state.app_state.get_telegram_status().await;
    let chat_history    = state.app_state.get_chat_history().await;

    Json(MachineStatus {
        active_ai_provider: provider,
        provider_chain,
        current_scan_interval_sec,
        daemon_uptime_sec: uptime,
        latest_snapshot,
        active_insights,
        telegram,
        chat_history,
    })
}

/// Handler for POST /api/chat.
/// Takes a user question, merges it with the latest system context, and queries the AI.
async fn chat(
    State(state): State<ApiState>,
    Json(payload): Json<ChatRequest>,
) -> Json<AnswerResponse> {
    // 1. Record the user message
    state.app_state.add_chat_message(crate::types::ChatMessage {
        timestamp: chrono::Utc::now(),
        text: payload.question.clone(),
        is_user: true,
        channel: "Web UI".to_string(),
        provider: None,
    }).await;

    // 2. Delegate to the shared chat router (same logic used by Telegram)
    let answer = crate::chat_router::handle_question(
        &payload.question,
        state.app_state.clone(),
        state.ai.clone(),
    ).await;

    // 3. Record the agent reply
    let provider_name = match &answer.source {
        crate::types::ProviderSource::LocalRules => Some("Local Rules".to_string()),
        crate::types::ProviderSource::Ollama(m)  => Some(format!("Ollama ({})", m)),
        crate::types::ProviderSource::OpenAI(m)  => Some(format!("OpenAI ({})", m)),
    };

    state.app_state.add_chat_message(crate::types::ChatMessage {
        timestamp: chrono::Utc::now(),
        text: answer.text.clone(),
        is_user: false,
        channel: "Web UI".to_string(),
        provider: provider_name,
    }).await;

    Json(answer)
}
