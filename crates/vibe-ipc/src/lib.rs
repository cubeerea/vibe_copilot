//! vibe-ipc: Wire protocol types for the vibe-copilot IPC layer.
//!
//! Length-prefixed JSON frames over UDS. Each frame is a DaemonRequest JSON.
//! Responses are DaemonResponse JSON frames.

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DaemonRequest {
    Hook(HookPayload),
    SubscribeDump {
        session_id: uuid::Uuid,
    },
    StatusBridge {
        session_id: uuid::Uuid,
        session_usage_pct: Option<f32>,
        weekly_rate_limit_pct: Option<f32>,
        context_window_used_pct: Option<f32>,
    },
    Ping,
    RegisterMcpClient {
        session_id: uuid::Uuid,
    },
    PhaseStart {
        phase_id: String,
        description: String,
        expected_steps: u32,
    },
    PhaseComplete {
        phase_id: String,
        summary: String,
        next_steps: String,
    },
    RequestCompact,
    GetSnapshot,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DaemonResponse {
    Ack,
    Snapshot(Box<vibe_core::SessionSnapshot>),
    Error { message: String },
    CompactRequestId { request_id: String },
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct HookPayload {
    pub session_id: uuid::Uuid,
    pub transcript_path: String,
    pub cwd: String,
    pub permission_mode: String,
    /// Mirrors the discriminant of `specific`. Populated at construction time.
    /// Skip deserialization: the `hook_event_name` tag is consumed by the
    /// flattened `HookSpecific` internally-tagged enum, so reading it here
    /// would fail. Callers that need the event type should match on `specific`.
    #[serde(skip_deserializing)]
    pub hook_event_name: HookEventName,
    #[serde(flatten)]
    pub specific: HookSpecific,
}

#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub enum HookEventName {
    /// Default variant used when HookPayload is deserialized (actual event type
    /// is always available via `specific`).
    #[default]
    #[serde(rename = "SessionStart")]
    SessionStart,
    #[serde(rename = "UserPromptSubmit")]
    UserPromptSubmit,
    #[serde(rename = "PreToolUse")]
    PreToolUse,
    #[serde(rename = "PostToolUse")]
    PostToolUse,
    #[serde(rename = "PreCompact")]
    PreCompact,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(tag = "hook_event_name", rename_all = "PascalCase")]
pub enum HookSpecific {
    SessionStart {
        source: String,
        model: Option<String>,
    },
    UserPromptSubmit {
        prompt: String,
    },
    PreToolUse {
        tool_name: String,
        tool_input: serde_json::Value,
        tool_use_id: String,
        /// Optional subagent fields (METR-06)
        #[serde(default)]
        agent_id: Option<String>,
        #[serde(default)]
        agent_type: Option<String>,
    },
    PostToolUse {
        tool_name: String,
        tool_input: serde_json::Value,
        tool_response: serde_json::Value,
        tool_use_id: String,
    },
    PreCompact {
        #[serde(default)]
        matcher: Option<String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daemon_request_ping_roundtrips() {
        let req = DaemonRequest::Ping;
        let json = serde_json::to_string(&req).expect("serialize");
        let restored: DaemonRequest = serde_json::from_str(&json).expect("deserialize");
        assert!(matches!(restored, DaemonRequest::Ping));
    }

    #[test]
    fn daemon_request_register_mcp_client_roundtrips() {
        let id = uuid::Uuid::new_v4();
        let req = DaemonRequest::RegisterMcpClient { session_id: id };
        let json = serde_json::to_string(&req).expect("serialize");
        let restored: DaemonRequest = serde_json::from_str(&json).expect("deserialize");
        match restored {
            DaemonRequest::RegisterMcpClient { session_id } => assert_eq!(session_id, id),
            other => panic!("Wrong variant: {:?}", other),
        }
    }

    #[test]
    fn daemon_request_phase_start_roundtrips() {
        let req = DaemonRequest::PhaseStart {
            phase_id: "auth-jwt".to_string(),
            description: "Add JWT validation middleware".to_string(),
            expected_steps: 5,
        };
        let json = serde_json::to_string(&req).expect("serialize");
        let restored: DaemonRequest = serde_json::from_str(&json).expect("deserialize");
        match restored {
            DaemonRequest::PhaseStart {
                phase_id,
                description,
                expected_steps,
            } => {
                assert_eq!(phase_id, "auth-jwt");
                assert_eq!(description, "Add JWT validation middleware");
                assert_eq!(expected_steps, 5);
            }
            other => panic!("Wrong variant: {:?}", other),
        }
    }

    #[test]
    fn daemon_request_phase_complete_roundtrips() {
        let req = DaemonRequest::PhaseComplete {
            phase_id: "auth-jwt".to_string(),
            summary: "JWT middleware implemented".to_string(),
            next_steps: "Add refresh token support".to_string(),
        };
        let json = serde_json::to_string(&req).expect("serialize");
        let restored: DaemonRequest = serde_json::from_str(&json).expect("deserialize");
        match restored {
            DaemonRequest::PhaseComplete {
                phase_id,
                summary,
                next_steps,
            } => {
                assert_eq!(phase_id, "auth-jwt");
                assert_eq!(summary, "JWT middleware implemented");
                assert_eq!(next_steps, "Add refresh token support");
            }
            other => panic!("Wrong variant: {:?}", other),
        }
    }

    #[test]
    fn daemon_request_request_compact_serializes_correctly() {
        let req = DaemonRequest::RequestCompact;
        let json = serde_json::to_string(&req).expect("serialize");
        assert_eq!(json, r#"{"kind":"request_compact"}"#);
        let restored: DaemonRequest = serde_json::from_str(&json).expect("deserialize");
        assert!(matches!(restored, DaemonRequest::RequestCompact));
    }

    #[test]
    fn daemon_request_get_snapshot_serializes_correctly() {
        let req = DaemonRequest::GetSnapshot;
        let json = serde_json::to_string(&req).expect("serialize");
        assert_eq!(json, r#"{"kind":"get_snapshot"}"#);
        let restored: DaemonRequest = serde_json::from_str(&json).expect("deserialize");
        assert!(matches!(restored, DaemonRequest::GetSnapshot));
    }

    #[test]
    fn daemon_response_compact_request_id_roundtrips() {
        let resp = DaemonResponse::CompactRequestId {
            request_id: "req-abc-123".to_string(),
        };
        let json = serde_json::to_string(&resp).expect("serialize");
        let restored: DaemonResponse = serde_json::from_str(&json).expect("deserialize");
        match restored {
            DaemonResponse::CompactRequestId { request_id } => {
                assert_eq!(request_id, "req-abc-123");
            }
            other => panic!("Wrong variant: {:?}", other),
        }
    }

    #[test]
    fn hook_specific_pre_tool_use_deserializes_without_agent_type() {
        let json = r#"{
            "hook_event_name": "PreToolUse",
            "tool_name": "bash",
            "tool_input": {"cmd": "ls"},
            "tool_use_id": "toolu_01"
        }"#;
        let specific: HookSpecific = serde_json::from_str(json).expect("deserialize");
        match specific {
            HookSpecific::PreToolUse {
                tool_name,
                agent_type,
                agent_id,
                ..
            } => {
                assert_eq!(tool_name, "bash");
                assert!(agent_type.is_none());
                assert!(agent_id.is_none());
            }
            other => panic!("Expected PreToolUse, got {:?}", other),
        }
    }

    #[test]
    fn hook_specific_pre_compact_deserializes_without_matcher() {
        let json = r#"{"hook_event_name": "PreCompact"}"#;
        let specific: HookSpecific = serde_json::from_str(json).expect("deserialize");
        match specific {
            HookSpecific::PreCompact { matcher } => {
                assert!(matcher.is_none());
            }
            other => panic!("Expected PreCompact, got {:?}", other),
        }
    }

    #[test]
    fn hook_event_name_serializes_as_pascal_case() {
        let name = HookEventName::SessionStart;
        let json = serde_json::to_string(&name).expect("serialize");
        assert_eq!(json, r#""SessionStart""#);

        let name = HookEventName::PreToolUse;
        let json = serde_json::to_string(&name).expect("serialize");
        assert_eq!(json, r#""PreToolUse""#);
    }

    #[test]
    fn daemon_request_subscribe_dump_roundtrips() {
        let id = uuid::Uuid::new_v4();
        let req = DaemonRequest::SubscribeDump { session_id: id };
        let json = serde_json::to_string(&req).expect("serialize");
        let restored: DaemonRequest = serde_json::from_str(&json).expect("deserialize");
        match restored {
            DaemonRequest::SubscribeDump { session_id } => assert_eq!(session_id, id),
            other => panic!("Wrong variant: {:?}", other),
        }
    }
}
