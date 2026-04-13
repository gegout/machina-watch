// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · lib.rs                                                 │
// │                                                                         │
// │  Library root — re-exports public modules so the integration test       │
// │  suite in tests/ can import types and functions without duplicating     │
// │  code or fighting Rust's binary-vs-library split.                       │
// │                                                                         │
// │  Only modules whose public API is needed in tests/ are re-exported.    │
// │  telegram.rs is NOT exposed here because it imports modules (ai,        │
// │  state, chat_router) that are private to the binary crate; its pure    │
// │  utility function split_message is re-exported via telegram_utils.      │
// └─────────────────────────────────────────────────────────────────────────┘

/// Authorization utilities tested in tests/telegram_tests.rs
pub mod authz;

/// Configuration structs (Config, TelegramConfig) tested externally
pub mod config;

/// Pure Telegram utilities (split_message) exported for integration tests.
/// This module contains only pure functions with no async or daemon deps.
pub mod telegram_utils;

/// Web UI HTML server tested in tests/ui_compliance.rs
pub mod web_ui;
