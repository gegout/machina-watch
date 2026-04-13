// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · lib.rs                                                 │
// │                                                                         │
// │  Library root — re-exports public modules so that the integration       │
// │  test suite in tests/ can import types and functions directly without   │
// │  duplicating code or fighting with Rust's binary-vs-library split.      │
// │                                                                         │
// │  Only modules whose public API needs to be tested are exposed here.     │
// └─────────────────────────────────────────────────────────────────────────┘

/// Web UI module — exposes `serve_ui()` for integration tests.
pub mod web_ui;
