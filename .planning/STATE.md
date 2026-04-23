---
gsd_state_version: 1.0
milestone: v1.0
milestone_name: milestone
status: completed
stopped_at: Completed 03-tauri-hud-memory-graph 03-06-PLAN.md — Phase 3 complete
last_updated: "2026-04-23T21:46:12.980Z"
last_activity: 2026-04-22 — Phase 2 complete + pivot applied (GSD extension reframe)
progress:
  total_phases: 5
  completed_phases: 3
  total_plans: 16
  completed_plans: 16
  percent: 40
---

# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-04-22)

**Core value:** A GSD user finishes a phase, sees the countdown, the session clears cleanly, and the HUD shows the graph of decisions and summaries that carried forward.
**Current focus:** Phase 3 — Tauri HUD + Memory Graph

## Current Position

Phase: 2 of 5 (MCP Server + vibe-phase Skill) — COMPLETE
Status: Phase 2 complete — ready for Phase 3 (Tauri HUD + Memory Graph)
Last activity: 2026-04-22 — Phase 2 complete + pivot applied (GSD extension reframe)

Progress: [████░░░░░░] 40% (Phases 1–2 complete)

## Performance Metrics

**Velocity:**
- Total plans completed: 9
- Average duration: n/a
- Total execution time: n/a

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| Phase 1 | 4/4 | - | - |
| Phase 2 | 5/5 | - | - |

**Recent Trend:**
- Last 5 plans: phases 1–2 complete
- Trend: on track

*Updated after each plan completion*
| Phase 01-daemon-foundation P01 | 20 | 2 tasks | 23 files |
| Phase 02-mcp-server-vibe-phase-skill P01 | 2 | 2 tasks | 2 files |
| Phase 02-mcp-server-vibe-phase-skill P00 | 4 | 2 tasks | 11 files |
| Phase 02-mcp-server-vibe-phase-skill P02 | 394 | 2 tasks | 3 files |
| Phase 02-mcp-server-vibe-phase-skill P03 | 5 | 2 tasks | 4 files |
| Phase 02-mcp-server-vibe-phase-skill P04 | 30 | 2 tasks | 11 files |
| Phase 03-tauri-hud-memory-graph P01 | 5 | 2 tasks | 4 files |
| Phase 03-tauri-hud-memory-graph P00 | 6 | 2 tasks | 23 files |
| Phase 03-tauri-hud-memory-graph P02 | 8 | 2 tasks | 3 files |
| Phase 03-tauri-hud-memory-graph PP03 | 90 | 1 tasks | 14 files |
| Phase 03-tauri-hud-memory-graph P05 | 3 | 2 tasks | 9 files |
| Phase 03-tauri-hud-memory-graph P04 | 6 | 2 tasks | 10 files |
| Phase 03-tauri-hud-memory-graph PP06 | 22 | 1 tasks | 1 files |
| Phase 03-tauri-hud-memory-graph P06 | 25 | 2 tasks | 2 files |

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

- **[Pivot 2026-04-22]**: Reframed vibe-copilot from standalone CC companion → GSD extension. 8 decisions locked:
  1. **Auto-clear over auto-compact** — GSD manages context at phase boundaries; mid-phase compaction is redundant under GSD workflow. COMP-03/COMP-08 deleted.
  2. **GSD hard dependency** — Daemon exits on startup if `.planning/` absent. Prevents silent degraded-mode footgun.
  3. **Auto-clear UX: countdown confirmation** — "Clearing in 5s [Enter / Esc]". User always has escape window.
  4. **Memory graph v1: per-project only** — Reads `.planning/phases/*/` artifacts. Cross-project deferred to v3.
  5. **Phase 5 (AST pruning) deleted** — Redundant under auto-clear model. Phase 6 renumbered → Phase 5.
  6. **Phase 3 reshaped** — Now includes memory graph panel (VIZ-01..03) + `.md` artifact browser alongside existing HUD-01..06.
  7. **Phase 4 renamed "Clear Orchestrator"** — COMP-* → CLEAR-*; adds `.planning/` file-watcher + MEM-01..04 + CLEAR-UX-01..03.
  8. **Keep project name `vibe-copilot`** — No crate rename; README reframes positioning.
- Architecture: MCP + hooks hybrid — only approach enabling Claude to actively signal phase boundaries
- Stack: Rust daemon + Tauri v2 HUD — performance, cross-platform binary distribution, menubar access
- Phase detection: MCP `phase_complete` primary, `.planning/VERIFICATION.md` file-watcher secondary (replaces heuristic fallback)
- Multi-session: per-session HUD processes in v1; aggregate view deferred to v2
- [Phase 01-daemon-foundation]: interprocess v2 requires tokio prelude import for Stream::connect — use interprocess::local_socket::tokio::prelude::* not root prelude
- [Phase 01-daemon-foundation]: DaemonRequest includes StatusBridge variant for vibe-cli status-bridge command (Wave 3 wire protocol)
- [Phase 01-daemon-foundation P02]: HookPayload::hook_event_name must be #[serde(skip_deserializing)] — serde flatten+internal-tag both consume the same JSON key, causing "missing field" on deserialization; actual event type always available via payload.specific
- [Phase 01-daemon-foundation P02]: RegistryHandle uses Arc<Mutex<RegistryHandle>> for get_or_spawn mutation safety; JoinSet tracks actor handles to prevent task leaks on shutdown
- [Phase 01-daemon-foundation P03]: Ingress handler parses DaemonRequest first, falls back to raw HookPayload — cleaner than relying on parse-failure ordering
- [Phase 01-daemon-foundation P03]: spawn_jsonl_tailer drives notify events in dedicated std::thread (not tokio) to avoid mixed runtime contexts with notify-debouncer-mini
- [Phase 01-daemon-foundation P03]: StatusBridge handler sends Ack and returns immediately; connection closes naturally without needing explicit close
- [Phase 01-daemon-foundation P04]: SubscribeDump handler clones ActorHandle while holding Mutex, releases lock before awaiting oneshot — prevents deadlock under concurrent hook ingress
- [Phase 01-daemon-foundation P04]: VIBE_SOCKET_PATH env var overrides default socket path for e2e test isolation
- [Phase 01-daemon-foundation P04]: DUMP_INTERVAL_MS env var (default 500ms) allows tests to set 100ms for fast snapshot delivery
- [Phase 02-mcp-server-vibe-phase-skill]: RegisterMcpClient carries session_id: uuid::Uuid (typed, not String) to maintain type safety at IPC boundary
- [Phase 02-mcp-server-vibe-phase-skill]: CompactRequestId in DaemonResponse is the reply to RequestCompact (not a new event type)
- [Phase 02-mcp-server-vibe-phase-skill]: rmcp 1.5.0 + schemars 1.0 added as workspace deps — schemars 0.8 incompatible with rmcp 1.x
- [Phase 02-mcp-server-vibe-phase-skill]: Non-exhaustive DaemonRequest/DaemonResponse variants return DaemonResponse::Error stub until Wave 1 implements them
- [Phase 02-mcp-server-vibe-phase-skill]: McpConnectionMap is Arc<DashMap> not Mutex — enables lock-free session lookup per connection without deadlock risk
- [Phase 02-mcp-server-vibe-phase-skill]: apply_phase_start writes to both SessionState.current_phase_id and Metrics.current_phase_id for dual consumer access (Phase 4 lightweight polling vs snapshot display)
- [Phase 02-mcp-server-vibe-phase-skill]: RegisterMcpClient keeps connection open so vibe-mcp can reuse same framed connection for all subsequent tool calls
- [Phase 02-mcp-server-vibe-phase-skill]: ErrorData (not McpError) is the tool error type in rmcp 1.5.0 — McpError does not exist in the crate
- [Phase 02-mcp-server-vibe-phase-skill]: ServerInfo::new(caps).with_instructions() required — InitializeResult is #[non_exhaustive] in rmcp 1.5.0, struct literal syntax fails
- [Phase 02-mcp-server-vibe-phase-skill]: CARGO_BIN_EXE_* cross-package: only set for current package binaries; use CARGO_MANIFEST_DIR fallback for external binary paths in e2e tests
- [Phase 02-mcp-server-vibe-phase-skill]: Box<DaemonResponse::Snapshot(Box<SessionSnapshot>)> wraps snapshot to keep enum variant size balanced — all construction sites updated
- [Phase 02-mcp-server-vibe-phase-skill]: dump_shows_current_phase test maintains single framed connection across RegisterMcpClient and PhaseStart — separate connections lose session routing context
- [Deferred — Phase 4]: `request_compact` MCP tool rename to `request_clear` deferred — renaming breaks wire protocol; deprecation path to be handled in Phase 4 alongside clear-orchestrator rework
- [Deferred — Phase 4]: SKILL.md copy update (mentions "compact" in examples) — cosmetic; update in Phase 4
- [Phase 03-tauri-hud-memory-graph]: Tray label is frontend-driven (update_tray_pct command) not Rust-loop-driven — frontend already has snapshot data, simpler than Arc<Mutex<TrayIcon>>
- [Phase 03-tauri-hud-memory-graph]: daemon_socket_path in DaemonClient respects VIBE_SOCKET_PATH env var override — mirrors vibe-daemon behavior for test isolation
- [Phase 03-tauri-hud-memory-graph]: Tauri macos-private-api feature must match macOSPrivateApi in tauri.conf.json — build script validates feature parity at compile time
- [Phase 03-tauri-hud-memory-graph]: TrayIcon placeholder requires 1x1 RGBA PNG (tauri::generate_context! validates icon format at compile time, rejects RGB)
- [Phase 03-tauri-hud-memory-graph]: pricing::cost_usd() uses string contains() match on model name for forward-compatible version handling
- [Phase 03-tauri-hud-memory-graph]: apply_overlay uses vibrancy blur not set_transparent — true transparency fails in production DMG (tauri#13415)
- [Phase 03-tauri-hud-memory-graph]: Display mode persisted to tauri-plugin-store settings.json; default is menubar when key absent
- [Phase 03-tauri-hud-memory-graph]: vitest v3 required over v2: v2 bundled Vite 5 conflicting with @sveltejs/vite-plugin-svelte 5.x (Vite 6 required)
- [Phase 03-tauri-hud-memory-graph]: svelteTesting() requires resolve.conditions:['node'] in user vitest.config so it can insert 'browser' before 'node' — without it, Svelte resolves to SSR entry in jsdom tests
- [Phase 03-tauri-hud-memory-graph]: CostPanel uses {#if visible} conditional render (not CSS display:none) so DOM absence assertions work in tests
- [Phase 03-tauri-hud-memory-graph]: get_planning_dir uses VIBE_PLANNING_DIR env var first then walk-up CWD strategy — never raw CWD join (macOS app bundle sets CWD to /)
- [Phase 03-tauri-hud-memory-graph]: build_graph returns empty nodes/edges for nonexistent planning dir (safe default, not Err) — frontend renders empty graph gracefully
- [Phase 03-tauri-hud-memory-graph]: resetAudioContext() exported from audio.ts for test singleton isolation — simpler than vi.resetModules() + re-import pattern
- [Phase 03-tauri-hud-memory-graph]: LazyStore mocked in component tests via vi.mock('@tauri-apps/plugin-store') to prevent Tauri IPC errors in jsdom
- [Phase 03-tauri-hud-memory-graph]: ALRT-06 cost alert thresholds implemented as number inputs in CostPanel, persisted on change event to settings.json
- [Phase 03-tauri-hud-memory-graph]: Display mode restore correctly in Rust main.rs startup — no frontend duplicate needed, avoids race condition
- [Phase 03-tauri-hud-memory-graph]: All Phase 3 integration wiring complete from Plans 02-05 — Task 1 verified without rewrites

### Pending Todos

None yet.

### Blockers/Concerns

**Phase 3 Pre-Work** (live CC smoke tests required before Phase 3 planning is finalized):

1. **SKIL-01/02: Unprompted skill invocation** — Install `skills/vibe-phase/SKILL.md` + `claude mcp add` + run live CC session. Confirm Claude calls `phase_start`/`phase_complete` without being asked. Defined in `02-VERIFICATION.md § pre_work_for_phase_03`.
2. **DAEM-04: Real MCP latency** — Run `request_compact` and `session_state` through live CC (not test harness). Confirm both return in < 60s.
3. **METR-08: `[vibe] current phase:` in `--dump`** — Run `phase_start` in live CC session, run `vibe-cli --dump`, confirm stderr line appears within 500ms.

**Standing concerns:**
- **Phase 3 overlay mode:** Transparent window is known broken in Tauri bundled macOS DMG (tauri#13415). Must test in production DMG, not dev mode. Fallback: frameless opaque window with vibrancy blur.
- **Phase 5 signing:** Start Apple Developer Program enrollment during Phase 3 — processing takes days.
- **IPC choice:** `interprocess 2.4.2` used for Windows compatibility; UDS is macOS/Linux-only (acceptable for v1 target users, documented in README).

## Session Continuity

Last session: 2026-04-23T21:46:12.978Z
Stopped at: Completed 03-tauri-hud-memory-graph 03-06-PLAN.md — Phase 3 complete
Resume file: None
