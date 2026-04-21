---
phase: 01-daemon-foundation
plan: 01
subsystem: workspace
tags: [rust, cargo, workspace, scaffold, ipc, types]
dependency-graph:
  requires: []
  provides: [vibe-core-types, vibe-ipc-types, cargo-workspace, ci-matrix]
  affects: [01-02, 01-03, 01-04]
tech-stack:
  added:
    - interprocess = "2.4.2" (cross-platform UDS via local sockets)
    - tokio = "1" (async runtime, current_thread for vibe-hook)
    - tokio-util = "0.7" with codec feature (LengthDelimitedCodec for framing)
    - serde + serde_json (JSON wire protocol)
    - uuid = "1" with v4+serde features (SessionId type)
    - dashmap = "6" (concurrent session registry, Wave 2)
    - clap = "4.5" with derive feature (CLI subcommands)
    - tracing + tracing-subscriber + tracing-appender (structured logging)
    - cargo-nextest (test runner with parallel/serial override)
  patterns:
    - Virtual workspace root (no [package] in root Cargo.toml)
    - Workspace-level dependency management via [workspace.dependencies]
    - current_thread tokio runtime in vibe-hook for cold-start minimization
    - LengthDelimitedCodec over interprocess local sockets for framing
    - serde tag-based enum dispatch for wire protocol messages
key-files:
  created:
    - Cargo.toml (virtual workspace root, 5 members, resolver=2)
    - Cargo.lock (locked dependencies)
    - deny.toml (cargo-deny license/advisory config)
    - .cargo/nextest.toml (test-threads=4, e2e override to 1, 30s timeout)
    - .github/workflows/ci.yml (3-platform matrix: ubuntu, macos-14, windows)
    - crates/vibe-core/Cargo.toml
    - crates/vibe-core/src/lib.rs (SessionId, TokenSample, Metrics, ActiveTool, SessionSnapshot, SnapshotCounters)
    - crates/vibe-ipc/Cargo.toml
    - crates/vibe-ipc/src/lib.rs (DaemonRequest, DaemonResponse, HookPayload, HookEventName, HookSpecific)
    - crates/vibe-hook/Cargo.toml
    - crates/vibe-hook/src/main.rs (current_thread hook forwarder stub)
    - crates/vibe-daemon/Cargo.toml
    - crates/vibe-daemon/src/lib.rs (module stubs)
    - crates/vibe-daemon/src/main.rs (clap: daemon + dump subcommands)
    - crates/vibe-daemon/src/hooks/mod.rs (Wave 2 stub)
    - crates/vibe-daemon/src/jsonl/mod.rs (Wave 3 stub)
    - crates/vibe-daemon/src/metrics/mod.rs (Wave 3 stub)
    - crates/vibe-daemon/src/registry.rs (Wave 2 stub)
    - crates/vibe-daemon/src/session.rs (Wave 2 stub)
    - crates/vibe-daemon/src/dump.rs (Wave 4 stub)
    - crates/vibe-daemon/tests/e2e_daemon.rs (3 ignored e2e stubs for Wave 4)
    - crates/vibe-cli/Cargo.toml
    - crates/vibe-cli/src/main.rs (vibe-copilot: daemon + dump + status-bridge subcommands)
  modified: []
decisions:
  - "assert_json_diff uses dashes (assert-json-diff) in Cargo registry, not underscores — fixed in workspace deps"
  - "interprocess v2 Stream::connect requires importing interprocess::local_socket::tokio::prelude::* trait — use tokio prelude not root prelude"
  - "DaemonRequest includes StatusBridge variant per architecture constraint for vibe-cli status-bridge command"
metrics:
  duration: ~20 minutes
  completed: 2026-04-21T20:07:50Z
  tasks-completed: 2
  files-created: 23
  tests-passing: 8
  tests-skipped: 3
---

# Phase 1 Plan 1: Cargo Workspace Scaffold Summary

**One-liner:** 5-crate Cargo workspace with `interprocess`-based UDS hook forwarder, serde tag-dispatched wire protocol types, and 3-platform GitHub Actions CI.

## Tasks Completed

| Task | Name | Status | Key Output |
|------|------|--------|------------|
| 1 | Cargo workspace root + vibe-core + vibe-ipc | Complete | Shared types + wire protocol with 8 unit tests |
| 2 | vibe-hook + vibe-daemon + vibe-cli stubs + CI | Complete | 5 compiled crates + CI YAML + nextest config |

## Verification Results

All four required commands passed:
- `cargo check --workspace --all-targets` — 0 errors, 0 warnings
- `cargo nextest run --workspace` — 8 passed, 3 skipped (e2e #[ignore])
- `cargo clippy --workspace --all-targets -- -D warnings` — 0 warnings
- `cargo fmt --check` — no formatting diff

## Crate Dependency Graph

```
vibe-cli ──depends──> vibe-daemon (lib)
vibe-cli ──depends──> vibe-core
vibe-cli ──depends──> vibe-ipc

vibe-daemon ──depends──> vibe-core
vibe-daemon ──depends──> vibe-ipc
vibe-daemon ──depends──> interprocess, dashmap, notify, clap, ...

vibe-hook ──depends──> vibe-ipc
vibe-hook ──depends──> interprocess (UDS connect)
vibe-hook ──depends──> tokio-util (LengthDelimitedCodec)

vibe-ipc ──depends──> vibe-core
vibe-core ──depends──> serde, uuid, chrono, thiserror
```

## Key Type Exports

### vibe-core (crates/vibe-core/src/lib.rs)

```rust
pub type SessionId = uuid::Uuid;

pub struct TokenSample { t_ms: u64, input: u32, output: u32, cache_creation: u32, cache_read: u32 }

pub struct Metrics {
    pub session_usage_pct: Option<f32>,      // METR-01: None for API users
    pub weekly_rate_limit_pct: Option<f32>,  // METR-02
    pub context_window_pct: f32,             // METR-03
    pub context_window_size: u32,
    pub tokens_per_min: u32,                 // METR-04
    pub active_tool: Option<ActiveTool>,     // METR-07
    pub active_agent: Option<String>,        // METR-06
    pub active_tool_calls: i32,
    pub jsonl_parse_errors_total: u64,
}

pub struct ActiveTool { name: String, tool_use_id: String, started_at_ms: u64 }
pub struct SessionSnapshot { session_id: SessionId, t_ms: u64, model: Option<String>, transcript_path: Option<String>, metrics: Metrics, counters: SnapshotCounters }
pub struct SnapshotCounters { hooks_received: u64, transcript_entries_parsed: u64 }
```

### vibe-ipc (crates/vibe-ipc/src/lib.rs)

```rust
pub enum DaemonRequest {
    Hook(HookPayload),
    SubscribeDump { session_id: uuid::Uuid },
    StatusBridge { session_id: uuid::Uuid, session_usage_pct: Option<f32>, weekly_rate_limit_pct: Option<f32>, context_window_used_pct: Option<f32> },
    Ping,
}

pub enum DaemonResponse { Ack, Snapshot(vibe_core::SessionSnapshot), Error { message: String } }
pub struct HookPayload { session_id, transcript_path, cwd, permission_mode, hook_event_name, specific }
pub enum HookEventName { SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PreCompact }
pub enum HookSpecific { SessionStart { source, model }, UserPromptSubmit { prompt }, PreToolUse { tool_name, tool_input, tool_use_id, agent_id, agent_type }, PostToolUse { ... }, PreCompact { matcher } }
```

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Crate name `assert_json_diff` does not exist on crates.io**
- **Found during:** Task 2 (first `cargo check`)
- **Issue:** The plan specified `assert_json_diff = "2"` in workspace dependencies, but the actual crate name on crates.io is `assert-json-diff` (with dashes)
- **Fix:** Renamed to `assert-json-diff = "2"` in workspace `Cargo.toml` and `crates/vibe-daemon/Cargo.toml`
- **Files modified:** `Cargo.toml`, `crates/vibe-daemon/Cargo.toml`

**2. [Rule 1 - Bug] `interprocess::local_socket::tokio::Stream::connect` requires tokio prelude trait**
- **Found during:** Task 2 (compile error in vibe-hook)
- **Issue:** The plan's `vibe-hook/src/main.rs` imported `interprocess::local_socket::{prelude::*, ...}` (root prelude) and called `Stream::connect(socket_path)`. The `connect` method is on the `Stream` trait in the tokio submodule prelude, requiring `interprocess::local_socket::tokio::prelude::*` instead
- **Fix:** Updated imports in `send_to_daemon` to use `interprocess::local_socket::tokio::prelude::*` and `interprocess::local_socket::tokio::Stream`, removed redundant `GenericFilePath`/`ToFsName` from that function (still used in `daemon_socket_path`)
- **Files modified:** `crates/vibe-hook/src/main.rs`

**3. [Rule 1 - Bug] Formatting applied to match rustfmt conventions**
- **Found during:** Final `cargo fmt --check`
- **Issue:** Several files had alignment-based spacing in struct fields, long attribute lines, and comment alignment that rustfmt reformats
- **Fix:** Ran `cargo fmt` to apply standard formatting to `vibe-core/src/lib.rs`, `vibe-ipc/src/lib.rs`, `vibe-daemon/src/lib.rs`, `vibe-cli/src/main.rs`

**4. [Architecture addition] Added `StatusBridge` variant to `DaemonRequest`**
- **Found during:** Task 1 (architecture constraint review)
- **Context:** The prompt's critical architecture constraints required `DaemonRequest` to include a `StatusBridge` variant matching the `vibe-cli status-bridge` subcommand. The plan's `<interfaces>` block omitted this variant, but it was required for `vibe-cli` to compile with the `StatusBridge` subcommand and for the IPC protocol to support the statusline bridge flow (Wave 3)
- **Fix:** Added `StatusBridge { session_id, session_usage_pct, weekly_rate_limit_pct, context_window_used_pct }` variant to `DaemonRequest`
- **Files modified:** `crates/vibe-ipc/src/lib.rs`

## Self-Check: PASSED

All 17 required files exist. Commit `cb8555f` (feat(daemon): Wave 1 — Cargo workspace scaffold + 5 crate stubs + CI) confirmed in git log.
