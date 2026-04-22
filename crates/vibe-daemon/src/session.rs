//! Per-session actor. One tokio task per CC session.
//! Owns all mutable state for a session; serializes mutations with no locks.
//! Fed by mpsc::Receiver<SessionEvent>.

use std::collections::VecDeque;
use tokio::sync::{mpsc, oneshot};
use vibe_core::{ActiveTool, Metrics, SessionId, SessionSnapshot, SnapshotCounters, TokenSample};
use vibe_ipc::{HookPayload, HookSpecific};

/// Events routed to a per-session actor from the ingress loop and JSONL tailer.
pub enum SessionEvent {
    /// A hook payload received from CC via vibe-hook.
    Hook(HookPayload),
    /// A parsed assistant turn from the JSONL tailer (Wave 3).
    Transcript(TranscriptUpdate),
    /// Status poll result from the CC statusline sidecar (Wave 3).
    StatusPoll(StatusUpdate),
    /// Dump request: reply with a current snapshot.
    DumpRequest(oneshot::Sender<SessionSnapshot>),
    /// Graceful shutdown.
    Shutdown,
}

/// Token and metric data from a parsed JSONL assistant turn (used by Wave 3).
#[derive(Debug, Clone)]
pub struct TranscriptUpdate {
    pub t_ms: u64,
    pub model: String,
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub cache_creation_input_tokens: u32,
    pub cache_read_input_tokens: u32,
    pub context_window_size: u32,
    pub stop_reason: Option<String>,
}

/// Status data from CC statusline JSON (used by Wave 3).
#[derive(Debug, Clone)]
pub struct StatusUpdate {
    pub session_usage_pct: Option<f32>,
    pub weekly_rate_limit_pct: Option<f32>,
    pub context_window_used_pct: Option<f32>,
}

/// All state for one CC session. Owned exclusively by the session actor task.
pub struct SessionState {
    pub session_id: SessionId,
    pub model: Option<String>,
    pub transcript_path: Option<String>,
    /// Ring buffer: last 60 token samples at ~1s granularity (METR-04).
    pub tokens_ring: VecDeque<TokenSample>,
    pub metrics: Metrics,
    pub counters: SnapshotCounters,
}

impl SessionState {
    pub fn new(session_id: SessionId) -> Self {
        Self {
            session_id,
            model: None,
            transcript_path: None,
            tokens_ring: VecDeque::with_capacity(60),
            metrics: Metrics::default(),
            counters: SnapshotCounters::default(),
        }
    }

    /// Apply a hook event to session state.
    pub fn apply_hook(&mut self, payload: HookPayload) {
        self.counters.hooks_received += 1;

        // Always capture transcript path from any hook
        if self.transcript_path.is_none() {
            self.transcript_path = Some(payload.transcript_path.clone());
        }

        match payload.specific {
            HookSpecific::SessionStart { model, .. } => {
                if let Some(m) = model {
                    self.model = Some(m);
                }
                tracing::debug!(session_id = %self.session_id, "SessionStart received");
            }
            HookSpecific::UserPromptSubmit { .. } => {
                // Wave 3 uses JSONL for token data; hook just counts events
                tracing::debug!(session_id = %self.session_id, "UserPromptSubmit received");
            }
            HookSpecific::PreToolUse {
                tool_name,
                tool_use_id,
                agent_type,
                ..
            } => {
                self.metrics.active_tool_calls += 1;
                let started_at_ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64;
                self.metrics.active_tool = Some(ActiveTool {
                    name: tool_name.clone(),
                    tool_use_id: tool_use_id.clone(),
                    started_at_ms,
                });
                // METR-06: track subagent if present
                if let Some(agent) = agent_type {
                    self.metrics.active_agent = Some(agent);
                }
                tracing::debug!(
                    session_id = %self.session_id,
                    tool = %tool_name,
                    tool_use_id = %tool_use_id,
                    active_tool_calls = self.metrics.active_tool_calls,
                    "PreToolUse"
                );
            }
            HookSpecific::PostToolUse { tool_use_id, .. } => {
                // Decrement, but never go below 0 (hooks are best-effort, see RESEARCH.md Pitfall 5)
                self.metrics.active_tool_calls = (self.metrics.active_tool_calls - 1).max(0);
                // Clear active_tool if the tool_use_id matches
                if self
                    .metrics
                    .active_tool
                    .as_ref()
                    .map(|t| t.tool_use_id.as_str())
                    == Some(tool_use_id.as_str())
                {
                    self.metrics.active_tool = None;
                    self.metrics.active_agent = None;
                }
                tracing::debug!(
                    session_id = %self.session_id,
                    active_tool_calls = self.metrics.active_tool_calls,
                    "PostToolUse"
                );
            }
            HookSpecific::PreCompact { .. } => {
                tracing::info!(session_id = %self.session_id, "PreCompact received");
                // Phase 4 will handle compact orchestration
            }
        }
    }

    /// Apply a JSONL transcript update (Wave 3 populates this).
    pub fn apply_transcript(&mut self, update: TranscriptUpdate) {
        self.counters.transcript_entries_parsed += 1;

        // Filter synthetic turns (RESEARCH.md: model == "<synthetic>" → all zeros)
        if update.model == "<synthetic>" {
            return;
        }

        // Update model if not yet set
        if self.model.is_none() {
            self.model = Some(update.model.clone());
        }
        self.metrics.context_window_size = update.context_window_size;

        // Compute context window % (METR-03)
        let context_used = update.input_tokens
            + update.cache_creation_input_tokens
            + update.cache_read_input_tokens;
        if update.context_window_size > 0 {
            self.metrics.context_window_pct =
                context_used as f32 / update.context_window_size as f32 * 100.0;
        }

        // Update ring buffer (METR-04)
        self.tokens_ring.push_back(TokenSample {
            t_ms: update.t_ms,
            input: update.input_tokens,
            output: update.output_tokens,
            cache_creation: update.cache_creation_input_tokens,
            cache_read: update.cache_read_input_tokens,
        });
        // Evict samples older than 60s
        while self
            .tokens_ring
            .front()
            .is_some_and(|s| update.t_ms.saturating_sub(s.t_ms) > 60_000)
        {
            self.tokens_ring.pop_front();
        }
        if self.tokens_ring.len() > 60 {
            self.tokens_ring.pop_front();
        }

        // Compute tokens/min (METR-04): sum output tokens in ring
        self.metrics.tokens_per_min = self.tokens_ring.iter().map(|s| s.output).sum();
    }

    /// Apply a status poll update (Wave 3 populates this).
    pub fn apply_status(&mut self, update: StatusUpdate) {
        self.metrics.session_usage_pct = update.session_usage_pct;
        self.metrics.weekly_rate_limit_pct = update.weekly_rate_limit_pct;
        if let Some(pct) = update.context_window_used_pct {
            self.metrics.context_window_pct = pct;
        }
    }

    /// Produce a snapshot of current state for `--dump` output.
    pub fn snapshot(&self) -> SessionSnapshot {
        SessionSnapshot {
            session_id: self.session_id,
            t_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            model: self.model.clone(),
            transcript_path: self.transcript_path.clone(),
            metrics: self.metrics.clone(),
            counters: self.counters.clone(),
        }
    }
}

/// The per-session actor task. Runs until Shutdown or channel close.
pub async fn session_actor(session_id: SessionId, mut rx: mpsc::Receiver<SessionEvent>) {
    let mut state = SessionState::new(session_id);
    tracing::info!(%session_id, "session actor started");

    while let Some(ev) = rx.recv().await {
        match ev {
            SessionEvent::Hook(payload) => state.apply_hook(payload),
            SessionEvent::Transcript(update) => state.apply_transcript(update),
            SessionEvent::StatusPoll(update) => state.apply_status(update),
            SessionEvent::DumpRequest(reply) => {
                let _ = reply.send(state.snapshot());
            }
            SessionEvent::Shutdown => {
                tracing::info!(%session_id, "session actor shutting down");
                break;
            }
        }
    }
    tracing::info!(%session_id, "session actor exited");
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn make_pre_tool_use(tool_use_id: &str) -> HookPayload {
        vibe_ipc::HookPayload {
            session_id: Uuid::new_v4(),
            transcript_path: "/tmp/test.jsonl".to_string(),
            cwd: "/tmp".to_string(),
            permission_mode: "default".to_string(),
            hook_event_name: vibe_ipc::HookEventName::PreToolUse,
            specific: vibe_ipc::HookSpecific::PreToolUse {
                tool_name: "Bash".to_string(),
                tool_input: serde_json::json!({"command": "ls"}),
                tool_use_id: tool_use_id.to_string(),
                agent_id: None,
                agent_type: None,
            },
        }
    }

    fn make_post_tool_use(tool_use_id: &str) -> HookPayload {
        vibe_ipc::HookPayload {
            session_id: Uuid::new_v4(),
            transcript_path: "/tmp/test.jsonl".to_string(),
            cwd: "/tmp".to_string(),
            permission_mode: "default".to_string(),
            hook_event_name: vibe_ipc::HookEventName::PostToolUse,
            specific: vibe_ipc::HookSpecific::PostToolUse {
                tool_name: "Bash".to_string(),
                tool_input: serde_json::json!({"command": "ls"}),
                tool_response: serde_json::json!({"output": "file.txt"}),
                tool_use_id: tool_use_id.to_string(),
            },
        }
    }

    #[test]
    fn new_state_has_zero_metrics() {
        let sid = Uuid::new_v4();
        let state = SessionState::new(sid);
        assert_eq!(state.metrics.active_tool_calls, 0);
        assert!(state.metrics.active_tool.is_none());
        assert!(state.metrics.session_usage_pct.is_none());
        assert_eq!(state.metrics.tokens_per_min, 0);
    }

    #[test]
    fn pre_tool_use_increments_active_calls() {
        let sid = Uuid::new_v4();
        let mut state = SessionState::new(sid);
        state.apply_hook(make_pre_tool_use("tool-001"));
        assert_eq!(state.metrics.active_tool_calls, 1);
        assert_eq!(state.metrics.active_tool.as_ref().unwrap().name, "Bash");
        assert_eq!(
            state.metrics.active_tool.as_ref().unwrap().tool_use_id,
            "tool-001"
        );
    }

    #[test]
    fn post_tool_use_decrements_active_calls() {
        let sid = Uuid::new_v4();
        let mut state = SessionState::new(sid);
        state.apply_hook(make_pre_tool_use("tool-001"));
        state.apply_hook(make_post_tool_use("tool-001"));
        assert_eq!(state.metrics.active_tool_calls, 0);
        assert!(state.metrics.active_tool.is_none());
    }

    #[test]
    fn active_tool_calls_never_goes_negative() {
        // Simulates Pitfall 5: PostToolUse without matching PreToolUse
        let sid = Uuid::new_v4();
        let mut state = SessionState::new(sid);
        state.apply_hook(make_post_tool_use("orphan-001"));
        assert_eq!(state.metrics.active_tool_calls, 0);
    }

    #[test]
    fn session_start_sets_model() {
        let sid = Uuid::new_v4();
        let mut state = SessionState::new(sid);
        state.apply_hook(vibe_ipc::HookPayload {
            session_id: sid,
            transcript_path: "/tmp/test.jsonl".to_string(),
            cwd: "/tmp".to_string(),
            permission_mode: "default".to_string(),
            hook_event_name: vibe_ipc::HookEventName::SessionStart,
            specific: vibe_ipc::HookSpecific::SessionStart {
                source: "startup".to_string(),
                model: Some("claude-sonnet-4-6".to_string()),
            },
        });
        assert_eq!(state.model.as_deref(), Some("claude-sonnet-4-6"));
    }

    #[test]
    fn snapshot_matches_state() {
        let sid = Uuid::new_v4();
        let mut state = SessionState::new(sid);
        state.apply_hook(make_pre_tool_use("tool-snap"));
        let snap = state.snapshot();
        assert_eq!(snap.session_id, sid);
        assert_eq!(snap.metrics.active_tool_calls, 1);
    }

    #[test]
    fn transcript_update_filters_synthetic_model() {
        let sid = Uuid::new_v4();
        let mut state = SessionState::new(sid);
        state.apply_transcript(TranscriptUpdate {
            t_ms: 1000,
            model: "<synthetic>".to_string(),
            input_tokens: 9999,
            output_tokens: 9999,
            cache_creation_input_tokens: 0,
            cache_read_input_tokens: 0,
            context_window_size: 200_000,
            stop_reason: None,
        });
        // Synthetic turn must be ignored
        assert_eq!(state.counters.transcript_entries_parsed, 1); // counted
        assert_eq!(state.metrics.context_window_pct, 0.0); // but not applied
        assert_eq!(state.metrics.tokens_per_min, 0);
    }

    #[test]
    fn transcript_update_computes_context_pct() {
        let sid = Uuid::new_v4();
        let mut state = SessionState::new(sid);
        state.apply_transcript(TranscriptUpdate {
            t_ms: 1000,
            model: "claude-sonnet-4-6".to_string(),
            input_tokens: 20_000,
            output_tokens: 500,
            cache_creation_input_tokens: 0,
            cache_read_input_tokens: 0,
            context_window_size: 200_000,
            stop_reason: None,
        });
        // context_used = input(20000) + cache_create(0) + cache_read(0) = 20000
        // 20000 / 200000 = 10%
        assert!((state.metrics.context_window_pct - 10.0).abs() < 0.01);
    }

    #[test]
    #[ignore = "wave 1: phase_start not yet in SessionEvent"]
    fn phase_start_sets_current_phase() {
        todo!("implement in 02-02-PLAN.md")
    }
}
