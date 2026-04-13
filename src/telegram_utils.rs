// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · telegram_utils.rs                                      │
// │                                                                         │
// │  Pure utility functions extracted from telegram.rs so they can be       │
// │  unit-tested via the library crate without pulling in async deps.       │
// └─────────────────────────────────────────────────────────────────────────┘

/// Splits a long message into chunks that each fit within `max_chars`.
///
/// Telegram has a hard 4096-character limit per message.  This function
/// splits at newline boundaries where possible to avoid mid-word breaks.
/// If a single line exceeds `max_chars`, it is hard-split at the limit.
///
/// # Returns
/// A `Vec<String>` where each element is a safe-to-send Telegram message.
pub fn split_message(text: &str, max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(100); // safety floor — never split below 100
    if text.len() <= max_chars {
        return vec![text.to_string()];
    }

    let mut parts   = Vec::new();
    let mut current = String::new();

    for line in text.split('\n') {
        // Hard-split lines that are individually too long
        if line.len() > max_chars {
            if !current.is_empty() {
                parts.push(current.trim_end().to_string());
                current = String::new();
            }
            let mut start = 0;
            while start < line.len() {
                let end = (start + max_chars).min(line.len());
                parts.push(line[start..end].to_string());
                start = end;
            }
            continue;
        }

        // Would adding this line overflow the current part?
        if current.len() + line.len() + 1 > max_chars && !current.is_empty() {
            parts.push(current.trim_end().to_string());
            current = String::new();
        }

        current.push_str(line);
        current.push('\n');
    }

    if !current.trim().is_empty() {
        parts.push(current.trim_end().to_string());
    }

    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_short_message_unchanged() {
        assert_eq!(split_message("hello", 4000), vec!["hello"]);
    }

    #[test]
    fn test_exact_limit_unchanged() {
        let s = "x".repeat(100);
        assert_eq!(split_message(&s, 100).len(), 1);
    }

    #[test]
    fn test_splits_at_newlines() {
        let msg = format!("{}\n{}", "a".repeat(60), "b".repeat(60));
        let parts = split_message(&msg, 100);
        assert!(parts.len() >= 2);
    }
}
