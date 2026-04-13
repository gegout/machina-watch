// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Cedric Gegout
//
// ┌─────────────────────────────────────────────────────────────────────────┐
// │  machina-watch · authz.rs                                               │
// │                                                                         │
// │  Authorization layer for the Telegram interface.                        │
// │  Implements an explicit allowlist model — private by default:           │
// │    • Only Telegram user IDs or chat IDs listed in config may interact   │
// │    • All other senders are silently rejected (no system data leaked)    │
// │    • Authorization is granted if user_id OR chat_id is in the list     │
// └─────────────────────────────────────────────────────────────────────────┘

/// Returns `true` if the sender is authorized to receive system information.
///
/// Authorization uses an explicit allowlist — access is **denied by default**.
/// A sender is granted access if **either**:
/// - their `user_id` is in `allowed_users`, OR
/// - the `chat_id` they messaged from is in `allowed_chats`
///
/// This allows both individual access (by user) and group access (by chat).
pub fn is_authorized(user_id: i64, chat_id: i64, allowed_users: &[i64], allowed_chats: &[i64]) -> bool {
    allowed_users.contains(&user_id) || allowed_chats.contains(&chat_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_authorized_by_user_id() {
        assert!(is_authorized(123, 999, &[123, 456], &[]));
    }

    #[test]
    fn test_authorized_by_chat_id() {
        assert!(is_authorized(999, 789, &[], &[789]));
    }

    #[test]
    fn test_authorized_by_either() {
        // user_id matches
        assert!(is_authorized(111, 999, &[111], &[222]));
        // chat_id matches
        assert!(is_authorized(999, 222, &[111], &[222]));
    }

    #[test]
    fn test_unauthorized_user() {
        assert!(!is_authorized(999, 999, &[123], &[456]));
    }

    #[test]
    fn test_empty_allowlists_deny_all() {
        // Empty allowlists = nobody can access (private by default)
        assert!(!is_authorized(1, 1, &[], &[]));
        assert!(!is_authorized(0, 0, &[], &[]));
    }

    #[test]
    fn test_user_id_zero_not_special() {
        // user_id 0 is not a magic override
        assert!(!is_authorized(0, 0, &[1], &[2]));
    }
}
