//! Hook payload parsing. Wraps vibe-ipc types with daemon-side helpers.
//! The raw CC JSON stdin goes to vibe-hook, which forwards to daemon as-is.
//! Daemon parses frames here into typed events.

pub mod server;

use vibe_ipc::HookPayload;

/// Parse a raw JSON frame (from UDS) into a typed HookPayload.
/// Returns Err on parse failure — caller should log-and-skip, never crash.
pub fn parse_hook_payload(frame: &[u8]) -> anyhow::Result<HookPayload> {
    // First try full typed parse
    match serde_json::from_slice::<HookPayload>(frame) {
        Ok(p) => Ok(p),
        Err(e) => {
            // Log the raw bytes (truncated) for debugging
            let preview = std::str::from_utf8(frame)
                .unwrap_or("<binary>")
                .chars()
                .take(200)
                .collect::<String>();
            tracing::warn!(error = %e, payload_preview = %preview, "hook payload parse failed");
            Err(e.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pre_tool_use_json(with_agent: bool) -> String {
        let agent_fields = if with_agent {
            r#","agent_id":"agent-abc","agent_type":"subagent""#
        } else {
            ""
        };
        format!(
            r#"{{
                "session_id": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
                "transcript_path": "/tmp/test.jsonl",
                "cwd": "/tmp",
                "permission_mode": "default",
                "hook_event_name": "PreToolUse",
                "tool_name": "Bash",
                "tool_input": {{"command": "ls"}},
                "tool_use_id": "toolu_abc123"
                {agent_fields}
            }}"#
        )
    }

    #[test]
    fn parses_session_start() {
        let json = r#"{
            "session_id": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
            "transcript_path": "/tmp/test.jsonl",
            "cwd": "/tmp",
            "permission_mode": "default",
            "hook_event_name": "SessionStart",
            "source": "startup",
            "model": "claude-sonnet-4-6"
        }"#;
        let payload = parse_hook_payload(json.as_bytes()).unwrap();
        assert!(matches!(
            payload.specific,
            vibe_ipc::HookSpecific::SessionStart { .. }
        ));
    }

    #[test]
    fn parses_pre_tool_use_without_agent() {
        let json = make_pre_tool_use_json(false);
        let payload = parse_hook_payload(json.as_bytes()).unwrap();
        match payload.specific {
            vibe_ipc::HookSpecific::PreToolUse {
                agent_type,
                tool_name,
                ..
            } => {
                assert_eq!(tool_name, "Bash");
                assert!(agent_type.is_none());
            }
            _ => panic!("expected PreToolUse"),
        }
    }

    #[test]
    fn parses_pre_tool_use_with_agent() {
        let json = make_pre_tool_use_json(true);
        let payload = parse_hook_payload(json.as_bytes()).unwrap();
        match payload.specific {
            vibe_ipc::HookSpecific::PreToolUse { agent_type, .. } => {
                assert_eq!(agent_type.as_deref(), Some("subagent"));
            }
            _ => panic!("expected PreToolUse"),
        }
    }

    #[test]
    fn parses_pre_compact_without_matcher() {
        let json = r#"{
            "session_id": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
            "transcript_path": "/tmp/test.jsonl",
            "cwd": "/tmp",
            "permission_mode": "default",
            "hook_event_name": "PreCompact"
        }"#;
        let payload = parse_hook_payload(json.as_bytes()).unwrap();
        assert!(matches!(
            payload.specific,
            vibe_ipc::HookSpecific::PreCompact { matcher: None }
        ));
    }

    #[test]
    fn returns_err_on_unknown_hook_event() {
        let json = r#"{
            "session_id": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
            "transcript_path": "/tmp/test.jsonl",
            "cwd": "/tmp",
            "permission_mode": "default",
            "hook_event_name": "UnknownFutureEvent",
            "some_field": "value"
        }"#;
        // Must not panic; returns Err
        let result = parse_hook_payload(json.as_bytes());
        assert!(result.is_err());
    }

    #[test]
    fn parses_user_prompt_submit() {
        let json = r#"{
            "session_id": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
            "transcript_path": "/tmp/test.jsonl",
            "cwd": "/tmp",
            "permission_mode": "default",
            "hook_event_name": "UserPromptSubmit",
            "prompt": "explain this code"
        }"#;
        let payload = parse_hook_payload(json.as_bytes()).unwrap();
        assert!(matches!(
            payload.specific,
            vibe_ipc::HookSpecific::UserPromptSubmit { .. }
        ));
    }

    #[test]
    fn parses_post_tool_use() {
        let json = r#"{
            "session_id": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
            "transcript_path": "/tmp/test.jsonl",
            "cwd": "/tmp",
            "permission_mode": "default",
            "hook_event_name": "PostToolUse",
            "tool_name": "Bash",
            "tool_input": {"command": "ls"},
            "tool_response": {"output": "file.txt"},
            "tool_use_id": "toolu_abc123"
        }"#;
        let payload = parse_hook_payload(json.as_bytes()).unwrap();
        assert!(matches!(
            payload.specific,
            vibe_ipc::HookSpecific::PostToolUse { .. }
        ));
    }
}
