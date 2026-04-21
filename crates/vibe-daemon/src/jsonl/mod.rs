//! JSONL transcript parser.
//! CC JSONL uses camelCase field names (sessionId, not session_id).
//! Parser is permissive: unknown entry types are TranscriptEntry::Unknown (log-and-skip).
//! Never panics on parse failures — all Err paths are log-and-skip.

pub mod tailer;

use serde::Deserialize;
use uuid::Uuid;

/// All known CC JSONL entry types. Unknown → Unknown variant.
/// CRITICAL: `#[serde(other)]` must be the LAST variant (serde requirement).
#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
pub enum TranscriptEntry {
    #[serde(rename = "assistant")]
    Assistant {
        #[serde(rename = "sessionId")]
        session_id: Uuid,
        timestamp: chrono::DateTime<chrono::Utc>,
        message: AssistantMessage,
    },
    #[serde(rename = "user")]
    User {
        #[serde(rename = "sessionId")]
        session_id: Uuid,
        timestamp: chrono::DateTime<chrono::Utc>,
    },
    /// Covers: system, attachment, file-history-snapshot, last-prompt,
    /// permission-mode, queue-operation, custom-title, and future unknown types.
    /// RESEARCH.md Pitfall 4: Anthropic adds new types without notice.
    #[serde(other)]
    Unknown,
}

impl TranscriptEntry {
    /// Extract session_id if this is a tracked entry type.
    pub fn session_id(&self) -> Option<Uuid> {
        match self {
            Self::Assistant { session_id, .. } => Some(*session_id),
            Self::User { session_id, .. } => Some(*session_id),
            Self::Unknown => None,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct AssistantMessage {
    pub model: String,
    #[serde(default)]
    pub usage: Option<Usage>,
    #[serde(default)]
    pub stop_reason: Option<String>,
}

impl AssistantMessage {
    /// True for the synthetic first turn CC generates (all-zero usage, model = "<synthetic>").
    /// RESEARCH.md: must be filtered from all token aggregations.
    pub fn is_synthetic(&self) -> bool {
        self.model == "<synthetic>"
    }
}

#[derive(Debug, Deserialize, Default, Clone)]
pub struct Usage {
    #[serde(default)]
    pub input_tokens: u32,
    #[serde(default)]
    pub output_tokens: u32,
    #[serde(default)]
    pub cache_creation_input_tokens: u32,
    #[serde(default)]
    pub cache_read_input_tokens: u32,
}

impl Usage {
    /// Context window consumption = input + cache_create + cache_read.
    /// Excludes output_tokens per CC statusline docs (verified in RESEARCH.md Pattern 4).
    pub fn context_used(&self) -> u32 {
        self.input_tokens
            .saturating_add(self.cache_creation_input_tokens)
            .saturating_add(self.cache_read_input_tokens)
    }
}

/// Model → context window size (tokens).
/// Default 200k. Extended/1M models → 1_000_000.
/// Source: CC statusline docs + RESEARCH.md.
pub fn context_window_size_for_model(model: &str) -> u32 {
    if model.contains("1m") || model.contains("extended") || model.contains("1-000k") {
        1_000_000
    } else {
        200_000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ASSISTANT_JSON: &str = r#"{
        "parentUuid": "abc",
        "isSidechain": false,
        "type": "assistant",
        "uuid": "def",
        "sessionId": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
        "timestamp": "2026-04-19T20:09:36.739Z",
        "message": {
            "id": "msg_01",
            "model": "claude-sonnet-4-6",
            "role": "assistant",
            "stop_reason": "end_turn",
            "type": "message",
            "usage": {
                "input_tokens": 1,
                "output_tokens": 102,
                "cache_creation_input_tokens": 1195,
                "cache_read_input_tokens": 82042
            }
        },
        "error": null,
        "userType": "external",
        "entrypoint": "cli",
        "cwd": "/tmp",
        "version": "2.1.114",
        "gitBranch": "HEAD"
    }"#;

    const SYNTHETIC_JSON: &str = r#"{
        "type": "assistant",
        "sessionId": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
        "timestamp": "2026-04-19T20:09:36.739Z",
        "message": {
            "model": "<synthetic>",
            "stop_reason": null,
            "usage": {
                "input_tokens": 0,
                "output_tokens": 0,
                "cache_creation_input_tokens": 0,
                "cache_read_input_tokens": 0
            }
        }
    }"#;

    const USER_JSON: &str = r#"{
        "type": "user",
        "sessionId": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
        "timestamp": "2026-04-19T20:09:36.739Z",
        "message": {"role": "user", "content": "hello"}
    }"#;

    const UNKNOWN_JSON: &str = r#"{
        "type": "file-history-snapshot",
        "sessionId": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
        "data": {"some": "payload"}
    }"#;

    #[test]
    fn parses_assistant_turn() {
        let entry: TranscriptEntry = serde_json::from_str(ASSISTANT_JSON).unwrap();
        match entry {
            TranscriptEntry::Assistant {
                message,
                session_id,
                ..
            } => {
                assert_eq!(message.model, "claude-sonnet-4-6");
                assert_eq!(message.usage.as_ref().unwrap().output_tokens, 102);
                assert_eq!(
                    message.usage.as_ref().unwrap().cache_read_input_tokens,
                    82042
                );
                assert_eq!(
                    session_id.to_string(),
                    "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be"
                );
                assert!(!message.is_synthetic());
            }
            _ => panic!("expected Assistant variant"),
        }
    }

    #[test]
    fn parses_synthetic_assistant_turn() {
        let entry: TranscriptEntry = serde_json::from_str(SYNTHETIC_JSON).unwrap();
        match entry {
            TranscriptEntry::Assistant { message, .. } => {
                assert!(message.is_synthetic());
                assert_eq!(message.usage.as_ref().unwrap().context_used(), 0);
            }
            _ => panic!("expected Assistant"),
        }
    }

    #[test]
    fn parses_user_turn() {
        let entry: TranscriptEntry = serde_json::from_str(USER_JSON).unwrap();
        assert!(matches!(entry, TranscriptEntry::User { .. }));
        assert!(entry.session_id().is_some());
    }

    #[test]
    fn unknown_type_is_not_panic() {
        let entry: TranscriptEntry = serde_json::from_str(UNKNOWN_JSON).unwrap();
        assert!(matches!(entry, TranscriptEntry::Unknown));
        assert!(entry.session_id().is_none());
    }

    #[test]
    fn context_used_excludes_output() {
        let usage = Usage {
            input_tokens: 1000,
            output_tokens: 500, // should NOT be counted
            cache_creation_input_tokens: 200,
            cache_read_input_tokens: 800,
        };
        assert_eq!(usage.context_used(), 2000); // 1000 + 200 + 800
    }

    #[test]
    fn context_window_size_default_200k() {
        assert_eq!(context_window_size_for_model("claude-sonnet-4-6"), 200_000);
    }

    #[test]
    fn context_window_size_extended_1m() {
        assert_eq!(
            context_window_size_for_model("claude-extended-1m"),
            1_000_000
        );
    }
}
