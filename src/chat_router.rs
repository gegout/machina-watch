// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · chat_router.rs                                         │
// │                                                                         │
// │  Shared question-answer pipeline.                                       │
// │  ALL chat channels (web UI, Telegram) converge here so that business    │
// │  logic is never duplicated across transports.                           │
// │                                                                         │
// │  Flow:                                                                  │
// │    question text                                                        │
// │      → fetch latest snapshot + insights from AppState                  │
// │      → delegate to AiProvider (Ollama / OpenAI / local rules)          │
// │      → return AnswerResponse { text, source }                          │
// └─────────────────────────────────────────────────────────────────────────┘

use crate::ai::AiProvider;
use crate::state::AppState;
use crate::types::{AnswerResponse, ProviderSource};
use std::sync::Arc;

/// Route a plain-text question through the full AI inference pipeline.
///
/// This is the **single shared entry point** used by:
/// - `chat_api.rs`  — web UI `POST /api/chat`
/// - `telegram.rs`  — free-text Telegram messages
///
/// Commands that produce fast local responses (e.g. `/status`, `/cpu`) are
/// handled directly in `telegram.rs` without going through this function,
/// keeping expensive AI calls opt-in only.
pub async fn handle_question(
    question: &str,
    app_state: Arc<AppState>,
    ai: Arc<AiProvider>,
) -> AnswerResponse {
    // Require an existing snapshot — the scanner must have run at least once
    let snapshot = match app_state.get_latest_snapshot().await {
        Some(s) => s,
        None => return AnswerResponse {
            text: "⏳ No system snapshot available yet. Please wait a moment and try again.".to_string(),
            source: ProviderSource::LocalRules,
        },
    };

    let insights = app_state.get_insights().await;
    let config   = app_state.config.read().await.clone();

    let (text, source) = ai.ask(question, &snapshot, &insights, &config).await;
    AnswerResponse { text, source }
}
