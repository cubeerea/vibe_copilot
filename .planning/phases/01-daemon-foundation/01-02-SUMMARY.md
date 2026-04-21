---
phase: 01-daemon-foundation
plan: 02
subsystem: daemon
tags: [rust, uds, interprocess, actor-model, dashmap, tokio, hooks, session]
dependency-graph:
  requires: [vibe-core-types, vibe-ipc-types, cargo-workspace]
  provides: [uds-ingress, session-registry, hook-parsing, actor-model]
  affects: [01-03, 01-04]
tech-stack:
  added:
    - interprocess 2.4.2 tokio::prelude::* (Listener + Stream traits for accept/connect)
    - dashmap 6 via DashMap<SessionId, mpsc::Sender<SessionEvent>> (session registry)
    - tokio_util::sync::CancellationToken (graceful actor shutdown)
    - tokio::task::JoinSet<()> (actor lifecycle tracking, no handle leaks)
  patterns:
    - Per-session actor pattern: one tokio::spawn per SessionId, fed by mpsc::Receiver<SessionEvent>
    - Lazy actor creation: get_or_spawn() on every hook, not just SessionStart
    - LengthDelimitedCodec framing over interprocess UDS streams
    - Stale socket detection: connect attempt on startup; ECONNREFUSED → unlink and rebind
    - serde skip_deserializing on HookPayload::hook_event_name to resolve flatten tag conflict
key-files:
  created:
    - crates/vibe-daemon/src/hooks/server.rs (UDS ingress: run_ingress, handle_connection, stale socket handling, daemon_socket_path)
  modified:
    - crates/vibe-daemon/src/hooks/mod.rs (parse_hook_payload + 7 unit tests)
    - crates/vibe-daemon/src/session.rs (SessionState, SessionEvent, session_actor + 8 unit tests)
    - crates/vibe-daemon/src/registry.rs (RegistryHandle with DashMap + JoinSet)
    - crates/vibe-daemon/src/lib.rs (pub use hooks::server::{run_ingress, daemon_socket_fs_path})
    - crates/vibe-daemon/src/main.rs (Commands::Daemon wired to run_ingress)
    - crates/vibe-ipc/src/lib.rs (HookEventName now Default; HookPayload::hook_event_name skip_deserializing)
decisions:
  - "HookPayload::hook_event_name marked #[serde(skip_deserializing)] + HookEventName derives Default — resolves serde flatten+internal-tag conflict where both fields consume the hook_event_name JSON key"
  - "interprocess tokio traits require tokio::prelude::* import separately from root prelude::* — use only tokio::prelude::* to avoid unused import warning"
  - "RegistryHandle wraps Arc<DashMap> + JoinSet + CancellationToken; Mutex<RegistryHandle> in main for get_or_spawn mutation safety"
metrics:
  duration: ~25 minutes
  completed: 2026-04-21
  tasks-completed: 2
  files-created: 1
  files-modified: 6
  tests-passing: 23
  tests-skipped: 3
---

# Phase 1 Plan 2: UDS Ingress + Session Registry + Hook Parsing + Actor Model Summary

**One-liner:** `interprocess 2.4.2` UDS ingress with `DashMap`-backed lazy session actor spawning, all 5 CC hook types parsed and routed to per-session `mpsc` actors with stale-socket cleanup on startup.

## Tasks Completed

| Task | Name | Status | Key Output |
|------|------|--------|------------|
| 1 | Hook payload parsing (hooks/mod.rs) + session actor (session.rs) | Complete | parse_hook_payload + SessionState + session_actor; 15 unit tests green |
| 2 | UDS ingress server (hooks/server.rs) + session registry (registry.rs) | Complete | run_ingress + RegistryHandle::get_or_spawn; full workspace clean |

## Verification Results

All four required commands passed:
- `cargo check --workspace --all-targets` — 0 errors, 0 warnings
- `cargo nextest run --workspace` — 23 passed, 3 skipped (pre-existing e2e #[ignore] stubs)
- `cargo clippy --workspace --all-targets -- -D warnings` — 0 warnings
- `cargo fmt --check` — no formatting diff

Commit: `9a30b22` — feat(daemon): Wave 2 — UDS ingress + session registry + hook parsing + actor model

## Public API Exported

```rust
// crates/vibe-daemon/src/lib.rs
pub use hooks::server::{run_ingress, daemon_socket_fs_path};

// run_ingress: bind UDS, loop accepting connections, route hooks to session actors
pub async fn run_ingress(registry: Arc<Mutex<RegistryHandle>>) -> anyhow::Result<()>

// parse_hook_payload: deserialize CC JSON bytes into typed HookPayload
pub fn parse_hook_payload(frame: &[u8]) -> anyhow::Result<HookPayload>

// RegistryHandle: DashMap-backed session actor lifecycle
pub struct RegistryHandle { registry: Registry, join_set: JoinSet<()>, cancel: CancellationToken }
impl RegistryHandle { pub fn get_or_spawn(&mut self, session_id: SessionId) -> ActorHandle }

// SessionState: per-session mutable state
pub struct SessionState { session_id, model, transcript_path, tokens_ring, metrics, counters }
impl SessionState { pub fn new(sid) -> Self; pub fn apply_hook(&mut self, p: HookPayload); pub fn snapshot(&self) -> SessionSnapshot }

// SessionEvent: messages routed to session actors
pub enum SessionEvent { Hook(HookPayload), Transcript(TranscriptUpdate), StatusPoll(StatusUpdate), DumpRequest(oneshot::Sender<SessionSnapshot>), Shutdown }

// session_actor: the per-session tokio task
pub async fn session_actor(session_id: SessionId, rx: mpsc::Receiver<SessionEvent>)
```

## Test Count: 23 total (15 new in this plan)

### hooks::tests (7 tests)
- `parses_session_start`
- `parses_pre_tool_use_without_agent`
- `parses_pre_tool_use_with_agent`
- `parses_pre_compact_without_matcher`
- `returns_err_on_unknown_hook_event`
- `parses_user_prompt_submit`
- `parses_post_tool_use`

### session::tests (8 tests)
- `new_state_has_zero_metrics`
- `pre_tool_use_increments_active_calls`
- `post_tool_use_decrements_active_calls`
- `active_tool_calls_never_goes_negative`
- `session_start_sets_model`
- `snapshot_matches_state`
- `transcript_update_filters_synthetic_model`
- `transcript_update_computes_context_pct`

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] HookPayload deserialization fails due to serde flatten + internal tag conflict**
- **Found during:** Task 1 (first test run — 6 of 7 hook parse tests failed with "missing field `hook_event_name`")
- **Issue:** `HookPayload` has both `pub hook_event_name: HookEventName` (a serde field) and `#[serde(flatten)] pub specific: HookSpecific` (where `HookSpecific` uses `#[serde(tag = "hook_event_name")]`). Serde's internally-tagged flatten consumes the `hook_event_name` JSON key for variant dispatch, leaving nothing for the outer field deserialization — resulting in "missing field" error.
- **Fix:** Added `#[serde(skip_deserializing)]` to `HookPayload::hook_event_name` and derived `Default` for `HookEventName` (defaulting to `SessionStart` as a dummy — actual event type is always available via `payload.specific`). The outer field remains for manual struct construction in tests and for serialization symmetry.
- **Files modified:** `crates/vibe-ipc/src/lib.rs`
- **Commit:** `9a30b22`

**2. [Rule 3 - Blocking] interprocess tokio trait methods require explicit tokio::prelude::* import**
- **Found during:** Task 2 (cargo check — `no method named 'accept' found` and `no associated item 'connect' found`)
- **Issue:** The plan snippet used `interprocess::local_socket::{prelude::*, ...}` (root prelude) but the `.accept()` method on the listener and `.connect()` on Stream are defined in tokio-specific traits (`interprocess::local_socket::traits::tokio::Listener` and `traits::tokio::Stream`) which are only in scope via `interprocess::local_socket::tokio::prelude::*`.
- **Fix:** Changed import to `use interprocess::local_socket::{tokio::prelude::*, GenericFilePath, ListenerOptions, ToFsName}` (omitting root `prelude::*` to avoid unused import clippy warning).
- **Files modified:** `crates/vibe-daemon/src/hooks/server.rs`
- **Commit:** `9a30b22`

**3. [Rule 1 - Bug] rustfmt reformatted long `matches!` macros and import blocks**
- **Found during:** Final `cargo fmt --check`
- **Fix:** Ran `cargo fmt` to apply standard formatting (multi-line `matches!` macro calls, single-line import block).
- **Files modified:** `crates/vibe-daemon/src/hooks/mod.rs`, `crates/vibe-daemon/src/hooks/server.rs`
- **Commit:** `9a30b22`

## Self-Check: PASSED

Files verified to exist:
- `/Users/hanksha/Code/vibe_copilot/crates/vibe-daemon/src/hooks/mod.rs` — FOUND
- `/Users/hanksha/Code/vibe_copilot/crates/vibe-daemon/src/hooks/server.rs` — FOUND
- `/Users/hanksha/Code/vibe_copilot/crates/vibe-daemon/src/session.rs` — FOUND
- `/Users/hanksha/Code/vibe_copilot/crates/vibe-daemon/src/registry.rs` — FOUND
- `/Users/hanksha/Code/vibe_copilot/crates/vibe-daemon/src/lib.rs` — FOUND
- `/Users/hanksha/Code/vibe_copilot/crates/vibe-daemon/src/main.rs` — FOUND
- `/Users/hanksha/Code/vibe_copilot/crates/vibe-ipc/src/lib.rs` — FOUND

Commit `9a30b22` confirmed in git log.
