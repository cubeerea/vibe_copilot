//! vibe-core: Shared domain types used across all vibe-copilot crates.

pub mod pricing;

pub type SessionId = uuid::Uuid;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TokenSample {
    pub t_ms: u64,
    pub input: u32,
    pub output: u32,
    pub cache_creation: u32,
    pub cache_read: u32,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Metrics {
    pub session_usage_pct: Option<f32>, // METR-01: None when rate_limits absent (API users)
    pub weekly_rate_limit_pct: Option<f32>, // METR-02
    pub context_window_pct: f32,        // METR-03
    pub context_window_size: u32,       // from model lookup
    pub tokens_per_min: u32,            // METR-04: rolling 60s
    pub active_tool: Option<ActiveTool>, // METR-07
    pub active_agent: Option<String>,   // METR-06: subagent_type
    pub active_tool_calls: i32,         // net count: pre - post
    pub jsonl_parse_errors_total: u64,
    /// METR-08: Current phase ID set by phase_start MCP tool call. None if no phase active.
    pub current_phase_id: Option<String>,
    /// METR-08: Current phase description set by phase_start. Maps to Metrics.current_phase_name.
    pub current_phase_name: Option<String>,
    /// METR-05: Estimated USD cost based on token counts. None when not in API mode.
    pub cost_usd: Option<f64>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ActiveTool {
    pub name: String,
    pub tool_use_id: String,
    pub started_at_ms: u64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SessionSnapshot {
    pub session_id: SessionId,
    pub t_ms: u64,
    pub model: Option<String>,
    pub transcript_path: Option<String>,
    pub metrics: Metrics,
    pub counters: SnapshotCounters,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct SnapshotCounters {
    pub hooks_received: u64,
    pub transcript_entries_parsed: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_default_has_none_options() {
        let m = Metrics::default();
        assert!(m.session_usage_pct.is_none());
        assert!(m.weekly_rate_limit_pct.is_none());
        assert_eq!(m.context_window_pct, 0.0);
        assert_eq!(m.tokens_per_min, 0);
        assert!(m.active_tool.is_none());
        assert!(m.active_agent.is_none());
        assert_eq!(m.active_tool_calls, 0);
        assert_eq!(m.jsonl_parse_errors_total, 0);
        assert!(m.current_phase_id.is_none());
        assert!(m.current_phase_name.is_none());
        assert!(m.cost_usd.is_none());
    }

    #[test]
    fn metrics_phase_fields_roundtrip() {
        let m = Metrics {
            current_phase_id: Some("auth-jwt".to_string()),
            current_phase_name: Some("Add JWT validation middleware".to_string()),
            ..Metrics::default()
        };
        let json = serde_json::to_string(&m).expect("serialize");
        let restored: Metrics = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored.current_phase_id.as_deref(), Some("auth-jwt"));
        assert_eq!(
            restored.current_phase_name.as_deref(),
            Some("Add JWT validation middleware")
        );
    }

    #[test]
    fn session_snapshot_roundtrips_json() {
        let snap = SessionSnapshot {
            session_id: uuid::Uuid::new_v4(),
            t_ms: 1_700_000_000_000,
            model: Some("claude-opus-4-5".to_string()),
            transcript_path: Some("/tmp/session.jsonl".to_string()),
            metrics: Metrics::default(),
            counters: SnapshotCounters {
                hooks_received: 5,
                transcript_entries_parsed: 42,
            },
        };

        let json = serde_json::to_string(&snap).expect("serialize");
        let restored: SessionSnapshot = serde_json::from_str(&json).expect("deserialize");

        assert_eq!(snap.session_id, restored.session_id);
        assert_eq!(snap.t_ms, restored.t_ms);
        assert_eq!(snap.model, restored.model);
        assert_eq!(
            snap.counters.hooks_received,
            restored.counters.hooks_received
        );
        assert_eq!(
            snap.counters.transcript_entries_parsed,
            restored.counters.transcript_entries_parsed
        );
    }

    #[test]
    fn session_snapshot_json_has_expected_keys() {
        let snap = SessionSnapshot {
            session_id: uuid::Uuid::nil(),
            t_ms: 0,
            model: None,
            transcript_path: None,
            metrics: Metrics::default(),
            counters: SnapshotCounters::default(),
        };

        let v: serde_json::Value = serde_json::to_value(&snap).expect("to_value");
        assert!(v.get("session_id").is_some());
        assert!(v.get("t_ms").is_some());
        assert!(v.get("metrics").is_some());
        assert!(v.get("counters").is_some());
    }
}
