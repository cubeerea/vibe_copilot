---
phase: 02-mcp-server-vibe-phase-skill
plan: "02"
subsystem: vibe-daemon
tags: [session-actor, ingress-server, mcp, phase-tracking, deadlock-prevention]
dependency_graph:
  requires: [02-01]
  provides: [daemon-phase-event-handling, mcp-connection-routing]
  affects: [02-03, 02-04]
tech_stack:
  added: [McpConnectionMap (Arc<DashMap<u64,Uuid>>)]
  patterns: [actor-oneshot-reply, deadlock-safe-mutex-release-before-await, connection-map-cleanup]
key_files:
  created: []
  modified:
    - crates/vibe-daemon/src/session.rs
    - crates/vibe-daemon/src/hooks/server.rs
    - crates/vibe-daemon/src/main.rs
decisions:
  - McpConnectionMap is Arc<DashMap> not Mutex — enables lock-free session lookup per connection
  - apply_phase_start writes to both SessionState.current_phase_id and Metrics.current_phase_id for dual consumer access
  - mcp_map.remove(&conn_id) added at all early-return paths plus the main loop exit to prevent map leaks
  - RegisterMcpClient keeps connection open (no return Ok) — subsequent tool calls reuse the same framed connection
metrics:
  duration: 6m 34s
  completed: 2026-04-22
  tasks_completed: 2
  files_modified: 3
requirements_met: [DAEM-04, METR-08]
---

# Phase 2 Plan 02: Daemon Session Actor + Ingress Handler Extension Summary

**One-liner:** Session actor gains phase event handling via 4 new SessionEvent variants; ingress server gains deadlock-safe MCP connection routing via Arc<DashMap> McpConnectionMap.

## What Was Built

### Task 1: Session actor extension (session.rs)

Extended `SessionEvent` with 4 new variants:
- `PhaseStart { phase_id, description, expected_steps, reply }` — writes to both SessionState and Metrics (METR-08)
- `PhaseComplete { phase_id, summary, next_steps, reply }` — stores PhaseCompletePayload for Phase 4 consumer
- `RequestCompact { reply }` — generates UUID via uuid::Uuid::new_v4(), stores in pending_compacts VecDeque
- `GetSnapshot { reply }` — one-shot snapshot (non-streaming, unlike DumpRequest loop)

Extended `SessionState` with 4 new fields:
- `current_phase_id: Option<String>` — mirrors metrics field for fast Phase 4 access
- `current_phase_description: Option<String>`
- `last_phase_complete: Option<PhaseCompletePayload>`
- `pending_compacts: VecDeque<String>`

Added `PhaseCompletePayload` struct. Added 3 apply methods and 4 new tests (including un-ignored `phase_start_sets_current_phase`).

### Task 2: Ingress server extension (server.rs + main.rs)

- Added `McpConnectionMap = Arc<DashMap<u64, uuid::Uuid>>` type alias (separate from RegistryHandle)
- Updated `run_ingress` to accept `mcp_map: McpConnectionMap` + `conn_counter`
- Updated `handle_connection` to accept `mcp_map` + `conn_id`
- Implemented all 5 new match arms: RegisterMcpClient, PhaseStart, PhaseComplete, RequestCompact, GetSnapshot
- All handlers follow deadlock-safe pattern: clone sender from DashMap/Mutex before awaiting
- `mcp_map.remove(&conn_id)` at all exit paths (3 early returns + end of connection loop)
- Updated main.rs to pass `McpConnectionMap::default()` to `run_ingress`

## Decisions Made

1. **McpConnectionMap is Arc<DashMap>** (not wrapped in Mutex) — DashMap has internal sharding for concurrent access; wrapping it in Mutex would reintroduce the deadlock risk we're trying to avoid.

2. **apply_phase_start writes to both fields** — `SessionState.current_phase_id` is for Phase 4's lightweight polling; `metrics.current_phase_id` is for snapshot consumers and the HUD display.

3. **RegisterMcpClient does not close connection** — Unlike Ping/StatusBridge which return Ok() immediately, RegisterMcpClient keeps the loop running. This allows vibe-mcp to reuse the same framed connection for all subsequent PhaseStart/PhaseComplete/etc. calls.

4. **mcp_map.remove at all exit paths** — Added to SubscribeDump, StatusBridge, Ping early-return paths in addition to the main loop exit. Belt-and-suspenders approach since vibe-mcp won't call those paths but correctness matters.

## Test Results

- **Session tests:** 12/12 passed (8 existing + 4 new)
- **All daemon lib tests:** 35/35 passed (0 skipped)
- **cargo build --workspace:** 0 errors

## Deviations from Plan

None — plan executed exactly as written. The 02-01 prerequisite (vibe-ipc/vibe-core extensions) had been partially implemented in prior commits; the config.json change was the only new work needed there.

## Self-Check

- [x] crates/vibe-daemon/src/session.rs — written and builds
- [x] crates/vibe-daemon/src/hooks/server.rs — written and builds
- [x] crates/vibe-daemon/src/main.rs — updated and builds
- [x] Task 1 commit: 8942c96
- [x] Task 2 commit: 21beece
- [x] 35/35 tests pass
- [x] cargo build --workspace exits 0

## Self-Check: PASSED
