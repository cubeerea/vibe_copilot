---
phase: 01-daemon-foundation
plan: 03
subsystem: daemon/jsonl,daemon/metrics
tags: [jsonl-tailer, metrics, status-bridge, file-watch, token-aggregation]
dependency_graph:
  requires: ["01-02"]
  provides: ["jsonl-parser", "metrics-helpers", "status-bridge-forwarding"]
  affects: ["session-actor", "ingress-handler"]
tech_stack:
  added: ["notify-debouncer-mini (100ms debounce)", "serde tagged-enum with #[serde(other)]"]
  patterns: ["offset-table persistence with atomic rename", "log-and-skip unknown JSONL types", "ring-buffer evict-at-snapshot"]
key_files:
  created:
    - crates/vibe-daemon/src/jsonl/tailer.rs
    - crates/vibe-daemon/src/metrics/status_poll.rs
  modified:
    - crates/vibe-daemon/src/jsonl/mod.rs
    - crates/vibe-daemon/src/metrics/mod.rs
    - crates/vibe-daemon/src/hooks/server.rs
    - crates/vibe-daemon/src/main.rs
    - crates/vibe-cli/src/main.rs
    - crates/vibe-cli/Cargo.toml
decisions:
  - "Ingress handler now tries DaemonRequest parse first, then falls back to raw HookPayload parse — cleaner than pattern-matching on parse errors"
  - "StatusBridge handler returns Ok early after ack; connection closes naturally"
  - "spawn_jsonl_tailer drives notify events in a dedicated std::thread (not tokio) to avoid mixed runtime"
metrics:
  duration_minutes: 25
  completed_date: "2026-04-21"
  tasks_completed: 2
  files_created: 2
  files_modified: 6
---

# Phase 1 Plan 3: Wave 3 JSONL Tailer + Metrics + Status-Bridge Summary

JSONL transcript tailer using notify-debouncer-mini with 100ms debounce, permissive serde parser for all known CC JSONL entry types, rolling 60s token ring buffer with evict-at-snapshot, and StatusBridge UDS routing from vibe-copilot CLI to session actors.

## What Was Built

### jsonl/mod.rs — JSONL transcript parser
- `TranscriptEntry` enum with `#[serde(tag = "type")]` + `#[serde(other)]` catch-all for unknown types
- `AssistantMessage` with `is_synthetic()` filter (model == `<synthetic>`)
- `Usage` struct with `context_used()` = input + cache_creation + cache_read (excludes output)
- `context_window_size_for_model()` returning 200_000 (standard) or 1_000_000 (extended/1m)
- 7 unit tests covering all entry variants, synthetic filter, context_used math, and model size mapping

### jsonl/tailer.rs — JSONL file tailer
- `JsonlTailer`: offset-table based tailer with `on_modified()` seek-and-read loop
- File truncation detection (size < offset → reset to 0)
- Offset persistence to `~/.vibe-copilot/state/tail_offsets.json` with atomic rename
- Stale entry cleanup (non-existent paths filtered on each write)
- `spawn_jsonl_tailer()`: notify-debouncer-mini watcher on `~/.claude/projects/` with 100ms debounce, driven in a dedicated `std::thread`
- Routes `TranscriptEntry::Assistant` turns to session actors via `try_send` (non-blocking)
- Unknown JSONL types logged and skipped — never panic

### metrics/mod.rs — metrics computation helpers
- `evict_old_samples()`: removes entries where `now_ms - t_ms > window_ms`, caps ring at 60 entries
- `compute_tokens_per_min()`: sums `output` field across ring (pure function, no state)
- 5 unit tests covering empty ring, sum correctness, eviction edge cases, cap-at-60

### metrics/status_poll.rs — CC statusline JSON parser
- `StatuslinePayload` with `rate_limits: Option<RateLimits>` (absent for API-mode users)
- `to_status_update()` maps to `crate::session::StatusUpdate` correctly
- `parse_statusline()` returns `Err` on invalid JSON (caller log-and-skips)
- 4 unit tests: full JSON, API-mode (no rate_limits → None fields), invalid JSON, missing session_id

### hooks/server.rs — StatusBridge ingress routing
- Ingress handler now tries `DaemonRequest` parse first, then falls back to raw `HookPayload`
- `StatusBridge` variant routes to session actor via `try_send(SessionEvent::StatusPoll(...))`
- Sends `DaemonResponse::Ack` and returns immediately after status bridge request
- `SubscribeDump` and `Ping` also handled with Ack

### main.rs (vibe-daemon) — JSONL tailer wiring
- `Commands::Daemon` now calls `spawn_jsonl_tailer(registry.clone())?` before `run_ingress`
- Extracts `registry` Arc from `RegistryHandle` before wrapping handle in `Arc<Mutex<_>>`

### vibe-cli/src/main.rs — status-bridge implementation
- `Commands::StatusBridge` reads stdin with 200ms timeout, parses statusline JSON
- Connects to daemon UDS with 150ms best-effort timeout (never blocks CC)
- Sends `DaemonRequest::StatusBridge` frame; prints "vibe-copilot: active" on stdout
- Added deps: `tokio-util`, `futures`, `interprocess`, `bytes`

## Test Coverage

| Module | Tests | Names |
|--------|-------|-------|
| jsonl::tests | 7 | parses_assistant_turn, parses_synthetic_assistant_turn, parses_user_turn, unknown_type_is_not_panic, context_used_excludes_output, context_window_size_default_200k, context_window_size_extended_1m |
| metrics::tests | 5 | compute_tokens_per_min_empty_ring, compute_tokens_per_min_sums_output, evict_removes_old_samples, evict_clears_entire_ring_when_all_old, evict_caps_at_60_samples |
| metrics::status_poll::tests | 4 | parses_full_status_with_rate_limits, api_mode_has_no_rate_limits, invalid_json_returns_err, missing_session_id_is_ok |
| **Total new tests** | **16** | |
| **Total workspace** | **39** | all passed |

## Exported Public API

- `vibe_daemon::jsonl::TranscriptEntry` — parsed JSONL entry enum
- `vibe_daemon::jsonl::AssistantMessage` — assistant message with is_synthetic()
- `vibe_daemon::jsonl::Usage` — token counts with context_used()
- `vibe_daemon::jsonl::context_window_size_for_model()` — model → context window size
- `vibe_daemon::jsonl::tailer::JsonlTailer` — tailer struct
- `vibe_daemon::jsonl::tailer::spawn_jsonl_tailer()` — starts background watcher thread
- `vibe_daemon::metrics::evict_old_samples()` — ring buffer eviction helper
- `vibe_daemon::metrics::compute_tokens_per_min()` — ring buffer sum
- `vibe_daemon::metrics::status_poll::StatuslinePayload` — CC statusline JSON type
- `vibe_daemon::metrics::status_poll::parse_statusline()` — JSON → StatuslinePayload

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Import] Added `use futures::SinkExt` to hooks/server.rs**
- Found during: Task 2 compilation
- Issue: `framed.send()` requires `SinkExt` trait in scope; file only had `StreamExt`
- Fix: Added `SinkExt` to the existing `use futures::` import
- Files modified: crates/vibe-daemon/src/hooks/server.rs

**2. [Rule 2 - Missing Import] Added `use interprocess::local_socket::traits::tokio::Stream as _` to vibe-cli**
- Found during: Task 2 compilation  
- Issue: `Stream::connect()` method requires the `Stream` trait in scope
- Fix: Added trait import as `_` (brought into scope without name collision)
- Files modified: crates/vibe-cli/src/main.rs

**3. [Rule 3 - Design Improvement] Ingress handler restructured to try DaemonRequest first**
- Found during: Task 2 implementation
- Issue: Original plan added StatusBridge handling inside the existing `Err` branch of hook parsing — this would silently fail if the frame was valid DaemonRequest JSON but invalid HookPayload JSON
- Fix: Restructured to parse DaemonRequest first, then fall back to raw HookPayload parsing
- This is strictly better: all DaemonRequest variants (Hook, StatusBridge, SubscribeDump, Ping) are handled cleanly without relying on parse-failure ordering

## Self-Check

All 39 tests pass. Commit `4813a5d` exists.

## Self-Check: PASSED
