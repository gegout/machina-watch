/// Integration tests for the Telegram channel of machina-watch.
///
/// Covers:
///   1. Authorization (allowlist logic)
///   2. TelegramConfig validation
///   3. Message splitting
///   4. Default configuration
///
/// Run with: cargo test --test telegram_tests

// ─────────────────────────────────────────────────────────────────────────
// SECTION 1: Authorization
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn test_authz_allows_listed_user_id() {
    assert!(machina_watch::authz::is_authorized(111, 999, &[111, 222], &[]));
}

#[test]
fn test_authz_allows_listed_chat_id() {
    assert!(machina_watch::authz::is_authorized(999, 333, &[], &[333]));
}

#[test]
fn test_authz_allows_when_both_match() {
    assert!(machina_watch::authz::is_authorized(111, 333, &[111], &[333]));
}

#[test]
fn test_authz_blocks_unknown_sender() {
    assert!(!machina_watch::authz::is_authorized(777, 888, &[111], &[222]));
}

#[test]
fn test_authz_empty_lists_deny_all() {
    // Private by default — empty allowlist = nobody
    assert!(!machina_watch::authz::is_authorized(1, 1, &[], &[]));
    assert!(!machina_watch::authz::is_authorized(0, 0, &[], &[]));
    assert!(!machina_watch::authz::is_authorized(i64::MAX, i64::MAX, &[], &[]));
}

#[test]
fn test_authz_user_id_not_chat_id() {
    // user_id 100 is authorized, but a different chat_id 100 should not be
    // unless it also appears in allowed_chats
    assert!(machina_watch::authz::is_authorized(100, 999, &[100], &[]));  // user_id match
    assert!(!machina_watch::authz::is_authorized(999, 100, &[100], &[])); // chat_id does not match user list
}

// ─────────────────────────────────────────────────────────────────────────
// SECTION 2: TelegramConfig Validation
// ─────────────────────────────────────────────────────────────────────────

use machina_watch::config::TelegramConfig;

fn valid_config() -> TelegramConfig {
    TelegramConfig {
        enabled:                 true,
        bot_token:               "123456:ABC".to_string(),
        mode:                    "polling".to_string(),
        poll_interval_seconds:   5,
        allowed_user_ids:        vec![123456789],
        allowed_chat_ids:        vec![],
        max_message_chars:       4000,
        request_timeout_seconds: 20,
    }
}

#[test]
fn test_config_valid_passes() {
    let cfg = valid_config();
    assert!(cfg.validate("real_token").is_ok());
}

#[test]
fn test_config_disabled_skips_validation() {
    // Disabled configs are always valid regardless of other fields
    let mut cfg = valid_config();
    cfg.enabled   = false;
    cfg.bot_token = String::new();
    cfg.allowed_user_ids.clear();
    assert!(cfg.validate("").is_ok());
}

#[test]
fn test_config_empty_resolved_token_fails() {
    let cfg = valid_config();
    let err = cfg.validate("").unwrap_err();
    assert!(err.contains("bot_token"), "Expected token error, got: {}", err);
}

#[test]
fn test_config_zero_poll_interval_fails() {
    let mut cfg = valid_config();
    cfg.poll_interval_seconds = 0;
    let err = cfg.validate("token").unwrap_err();
    assert!(err.contains("poll_interval_seconds"), "Got: {}", err);
}

#[test]
fn test_config_empty_allowlists_fails() {
    let mut cfg = valid_config();
    cfg.allowed_user_ids.clear();
    cfg.allowed_chat_ids.clear();
    let err = cfg.validate("token").unwrap_err();
    assert!(err.contains("empty"), "Got: {}", err);
}

#[test]
fn test_config_unsupported_mode_fails() {
    let mut cfg = valid_config();
    cfg.mode = "webhook".to_string();
    let err = cfg.validate("token").unwrap_err();
    assert!(err.contains("webhook") || err.contains("mode"), "Got: {}", err);
}

#[test]
fn test_config_polling_mode_passes() {
    let cfg = valid_config();
    assert!(cfg.validate("token").is_ok());
}

// ─────────────────────────────────────────────────────────────────────────
// SECTION 3: Message Splitting
// ─────────────────────────────────────────────────────────────────────────

use machina_watch::telegram_utils::split_message;

#[test]
fn test_split_short_message_unchanged() {
    let msg = "Hello, world!";
    let parts = split_message(msg, 4000);
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0], msg);
}

#[test]
fn test_split_exact_limit_unchanged() {
    let msg: String = std::iter::repeat('a').take(100).collect();
    let parts = split_message(&msg, 100);
    assert_eq!(parts.len(), 1);
}

#[test]
fn test_split_long_message_into_parts() {
    // 300 chars split at 100
    let line: String = std::iter::repeat('a').take(98).collect();
    let msg = format!("{}\n{}\n{}", line, line, line);
    let parts = split_message(&msg, 100);
    assert!(parts.len() >= 2, "Expected multiple parts, got {}", parts.len());
}

#[test]
fn test_split_preserves_all_content() {
    let msg = "Line one\nLine two\nLine three\nLine four\nLine five";
    let parts = split_message(msg, 20);
    let reconstructed = parts.join("\n");
    // All original words must be present
    for word in ["one", "two", "three", "four", "five"] {
        assert!(reconstructed.contains(word), "Missing '{}' in split output", word);
    }
}

#[test]
fn test_split_empty_string() {
    let parts = split_message("", 4000);
    // Empty input should produce no parts or one empty part — both acceptable
    assert!(parts.is_empty() || parts[0].is_empty());
}

#[test]
fn test_split_respects_max_chars_per_part() {
    let msg = "word ".repeat(500); // 2500 chars
    let parts = split_message(&msg, 200);
    for part in &parts {
        assert!(
            part.len() <= 200,
            "Part length {} exceeds max 200: {:?}",
            part.len(), &part[..part.len().min(50)]
        );
    }
}

#[test]
fn test_split_single_line_longer_than_limit_hard_split() {
    // A single word longer than max_chars must still be split
    let long_word = "x".repeat(500);
    let parts = split_message(&long_word, 100);
    assert!(parts.len() >= 5, "Expected hard split, got {} parts", parts.len());
    for part in &parts {
        assert!(part.len() <= 100);
    }
}

// ─────────────────────────────────────────────────────────────────────────
// SECTION 4: Default Config
// ─────────────────────────────────────────────────────────────────────────

use machina_watch::config::Config;

#[test]
fn test_telegram_disabled_by_default() {
    let cfg = Config::default();
    // Telegram must be opt-in — None means not configured/disabled
    assert!(
        cfg.telegram.is_none(),
        "Telegram should be None by default (disabled)"
    );
}

#[test]
fn test_default_config_has_valid_port() {
    let cfg = Config::default();
    assert_eq!(cfg.port, 8765);
}
