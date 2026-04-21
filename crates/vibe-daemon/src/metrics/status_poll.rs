//! CC statusline JSON parser and bridge receiver.
//!
//! CC calls `vibe-copilot status-bridge` on every assistant message (+ 300ms debounce).
//! The bridge reads the statusline JSON from stdin, forwards to the daemon, and prints
//! a minimal status string to stdout (used by CC's own statusline display).
//!
//! METR-01/02: `rate_limits.*` is absent for API-mode users → fields are Option<f32>.
//! RESEARCH.md Pattern 6: statusline piggyback is zero-cost (no subprocess).

use serde::Deserialize;

/// Outer statusline JSON wrapper.
#[derive(Debug, Deserialize)]
pub struct StatuslinePayload {
    /// CC session ID (matches hook session_id; may be absent in some contexts)
    #[serde(default)]
    pub session_id: Option<uuid::Uuid>,

    /// Rate limits (absent for API-mode users — METR-01/02).
    #[serde(default)]
    pub rate_limits: Option<RateLimits>,

    /// Context window usage (always present).
    #[serde(default)]
    pub context_window: Option<ContextWindow>,
}

#[derive(Debug, Deserialize)]
pub struct RateLimits {
    #[serde(default)]
    pub five_hour: Option<RateLimit>,
    #[serde(default)]
    pub seven_day: Option<RateLimit>,
}

#[derive(Debug, Deserialize)]
pub struct RateLimit {
    pub used_percentage: f32,
    #[serde(default)]
    pub resets_at: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ContextWindow {
    #[serde(default)]
    pub used_percentage: Option<f32>,
}

impl StatuslinePayload {
    /// Extract the StatusUpdate for the session actor.
    pub fn to_status_update(&self) -> crate::session::StatusUpdate {
        crate::session::StatusUpdate {
            session_usage_pct: self
                .rate_limits
                .as_ref()
                .and_then(|r| r.five_hour.as_ref())
                .map(|l| l.used_percentage),
            weekly_rate_limit_pct: self
                .rate_limits
                .as_ref()
                .and_then(|r| r.seven_day.as_ref())
                .map(|l| l.used_percentage),
            context_window_used_pct: self
                .context_window
                .as_ref()
                .and_then(|cw| cw.used_percentage),
        }
    }
}

/// Parse a raw statusline JSON string into a StatuslinePayload.
/// Returns Err on parse failure — caller should log-and-skip.
pub fn parse_statusline(json: &str) -> anyhow::Result<StatuslinePayload> {
    Ok(serde_json::from_str(json)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_STATUS_JSON: &str = r#"{
        "session_id": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
        "rate_limits": {
            "five_hour": { "used_percentage": 72.4, "resets_at": "2026-04-19T21:30:00Z" },
            "seven_day": { "used_percentage": 18.1 }
        },
        "context_window": {
            "used_percentage": 8.0
        }
    }"#;

    const API_MODE_JSON: &str = r#"{
        "session_id": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
        "context_window": { "used_percentage": 12.5 }
    }"#;

    #[test]
    fn parses_full_status_with_rate_limits() {
        let payload = parse_statusline(FULL_STATUS_JSON).unwrap();
        let update = payload.to_status_update();
        assert!((update.session_usage_pct.unwrap() - 72.4).abs() < 0.01);
        assert!((update.weekly_rate_limit_pct.unwrap() - 18.1).abs() < 0.01);
        assert!((update.context_window_used_pct.unwrap() - 8.0).abs() < 0.01);
    }

    #[test]
    fn api_mode_has_no_rate_limits() {
        let payload = parse_statusline(API_MODE_JSON).unwrap();
        let update = payload.to_status_update();
        assert!(
            update.session_usage_pct.is_none(),
            "API-mode users have no rate_limits"
        );
        assert!(update.weekly_rate_limit_pct.is_none());
        assert!((update.context_window_used_pct.unwrap() - 12.5).abs() < 0.01);
    }

    #[test]
    fn invalid_json_returns_err() {
        assert!(parse_statusline("{not valid json}").is_err());
    }

    #[test]
    fn missing_session_id_is_ok() {
        let json = r#"{"context_window": {"used_percentage": 5.0}}"#;
        let payload = parse_statusline(json).unwrap();
        assert!(payload.session_id.is_none());
    }
}
