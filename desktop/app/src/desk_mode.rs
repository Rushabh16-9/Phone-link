// SPDX-License-Identifier: GPL-3.0-or-later
//! Smart Two-Way Presence ("Desk Mode"):
//! - When the user is actively typing/mousing on the PC and the phone is nearby,
//!   silences phone notification chimes so only PC toasts alert.
//! - When the user walks away from the PC after being idle, triggers walk-away rules.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenceDecision {
    ActiveAtDesk,
    AwayFromDesk,
    Unknown,
}

/// Evaluates whether the user is actively at the PC desk.
pub fn evaluate_presence(user_active_recently: bool, phone_nearby: Option<bool>) -> PresenceDecision {
    match (user_active_recently, phone_nearby) {
        (true, Some(true)) => PresenceDecision::ActiveAtDesk,
        (false, Some(false)) => PresenceDecision::AwayFromDesk,
        _ => PresenceDecision::Unknown,
    }
}

/// Returns `true` when phone notification chimes should be quieted because the
/// user is actively working on the PC right next to the phone.
pub fn should_quiet_phone_alerts(desk_mode_enabled: bool, decision: PresenceDecision) -> bool {
    desk_mode_enabled && decision == PresenceDecision::ActiveAtDesk
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desk_mode_presence_decisions() {
        let at_desk = evaluate_presence(true, Some(true));
        assert_eq!(at_desk, PresenceDecision::ActiveAtDesk);
        assert!(should_quiet_phone_alerts(true, at_desk));
        assert!(!should_quiet_phone_alerts(false, at_desk));

        let away = evaluate_presence(false, Some(false));
        assert_eq!(away, PresenceDecision::AwayFromDesk);
        assert!(!should_quiet_phone_alerts(true, away));
    }
}
