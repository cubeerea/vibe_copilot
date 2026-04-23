# Roadmap: Vibe Copilot

## Overview

Vibe Copilot is a GSD extension that ships in five phases. Phase 1 lays all the daemon plumbing — hook receiver, JSONL tailer, metrics aggregator, and UDS socket — so that everything downstream has live session data. Phase 2 adds the MCP stdio server and the `vibe-phase` skill, teaching Claude to actively signal phase boundaries. Phase 3 makes the daemon visible: the Tauri HUD with all three display modes, every dashboard panel, the full alert system, and the memory graph that shows the `.md` artifact graph from `.planning/phases/*/`. The product is demo-able at the end of Phase 3. Phase 4 is the wedge: the Clear Orchestrator — a `.planning/` file-watcher that detects phase boundaries, presents a countdown confirmation to the user, auto-clears the CC session, and logs each clear to `clears.jsonl` alongside a memory graph snapshot. Phase 5 ships signed binaries across macOS/Linux/Windows via Homebrew and `cargo install`, with first-run GSD detection.

## Phases

**Phase Numbering:**
- Integer phases (1, 2, 3): Planned milestone work
- Decimal phases (2.1, 2.2): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

- [x] **Phase 1: Daemon Foundation** - Hook receiver, JSONL tailer, metrics aggregator, UDS socket — the plumbing everything depends on
- [x] **Phase 2: MCP Server + vibe-phase Skill** - Expose phase tools over MCP and teach Claude to signal phase boundaries
- [x] **Phase 3: Tauri HUD + Memory Graph** - Menubar, sidebar, and overlay modes; every dashboard panel; full alert system; memory graph panel with phase-flow visualization and `.md` artifact browser (completed 2026-04-23)
- [ ] **Phase 4: Clear Orchestrator** - Phase boundary detection via `.planning/` file-watcher, countdown confirmation UX, auto-clear ritual, memory graph ingest, `clears.jsonl` audit log
- [ ] **Phase 5: Distribution** - Signed binaries, Homebrew tap, cargo install, first-run GSD detection, README + skill packaging

## Phase Details

### Phase 1: Daemon Foundation
**Goal**: A persistent Rust daemon receives every Claude Code hook, tails the JSONL transcript, and surfaces per-session metrics ready for display.
**Depends on**: Nothing (first phase)
**Requirements**: DAEM-01, DAEM-02, DAEM-03, DAEM-05, DAEM-06, METR-01, METR-02, METR-03, METR-04, METR-06, METR-07
**Status**: Complete (2026-04-21)
**Success Criteria** (what must be TRUE):
  1. A user starts a Claude Code session and the daemon binds `~/.vibe-copilot/daemon.sock`, registers the session by ID, and stays alive across subsequent CC sessions
  2. Every Claude Code hook event (SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PreCompact) is parsed and routed to the correct per-session state within 200ms of firing
  3. Running `vibe-copilot --dump <session_id>` prints live metrics: session usage %, weekly rate-limit %, context window %, rolling tokens/min, active tool, active skill/agent — all updating as the CC session progresses
  4. The daemon survives a Claude Code session ending and correctly attaches to a new session without restart
**Plans**: 4/4 complete

Plans:
- [x] 01-01-PLAN.md — Cargo workspace scaffold + vibe-core + vibe-ipc types + vibe-hook + vibe-daemon + vibe-cli stubs + CI + nextest
- [x] 01-02-PLAN.md — UDS ingress (interprocess 2.4.2) + session registry (DashMap) + hook parsing (all 5 types) + per-session actors
- [x] 01-03-PLAN.md — JSONL tailer (notify-debouncer-mini + offset table) + metrics computation + status poll parser
- [x] 01-04-PLAN.md — `--dump` CLI + SubscribeDump ingress handler + e2e integration tests + human verification

### Phase 2: MCP Server + vibe-phase Skill
**Goal**: Claude can actively signal phase boundaries via MCP tool calls, and the `vibe-phase` skill teaches it when and how to do so.
**Depends on**: Phase 1
**Requirements**: DAEM-04, METR-08, SKIL-01, SKIL-02, SKIL-03
**Status**: Complete (2026-04-22)
**Success Criteria** (what must be TRUE):
  1. The daemon runs as an MCP stdio server registered in `~/.claude.json` and exposes four tools: `phase_start`, `phase_complete`, `request_compact`, `session_state`
  2. When Claude calls `phase_start(phase_id, description, expected_steps)` the daemon records the phase and `--dump` shows the current phase name and number immediately
  3. When Claude calls `phase_complete(phase_id, summary, next_steps)` the daemon captures the payload and makes it available to the clear pipeline (even before Phase 4 consumes it)
  4. Installing `skills/vibe-phase/` as a single file in a project causes Claude to call `phase_start` and `phase_complete` at sensible boundaries without further prompting
  5. `request_compact` and `session_state` return a request ID immediately (no call blocks longer than MCP's 60s timeout)
**Plans**: 5/5 complete

Plans:
- [x] 02-00-PLAN.md — Wave 0: vibe-mcp crate scaffold + all test stubs (Nyquist) + skills/vibe-phase/SKILL.md
- [x] 02-01-PLAN.md — Wave 1a: IPC type extensions (vibe-ipc) + Metrics phase fields (vibe-core)
- [x] 02-02-PLAN.md — Wave 1b: Session actor phase events + ingress McpConnectionMap routing
- [x] 02-03-PLAN.md — Wave 2: vibe-mcp binary — UdsClient + VibeMcpServer with 4 tools + e2e tests
- [x] 02-04-PLAN.md — Wave 3: --dump phase output + dump_shows_current_phase test + human checkpoint

### Phase 3: Tauri HUD + Memory Graph
**Goal**: A user glances at a live HUD — in menubar, sidebar, or overlay mode — and sees every relevant metric plus visual/audio alerts at configured thresholds; a memory graph panel shows the phase-flow diagram and lets them browse `.md` artifacts from `.planning/phases/*/`.
**Depends on**: Phase 2
**Requirements**: HUD-01, HUD-02, HUD-03, HUD-04, HUD-05, HUD-06, METR-05, VIZ-01, VIZ-02, VIZ-03, ALRT-01, ALRT-02, ALRT-03, ALRT-04, ALRT-05, ALRT-06
**Success Criteria** (what must be TRUE):
  1. A user launches Vibe Copilot and sees a menubar icon displaying live session usage %; clicking it expands a dashboard with bars for session usage, weekly rate-limit, context window, tokens/min sparkline, active skill/agent with elapsed time, MCP tool in flight, and current phase
  2. The user can switch between menubar, dockable sidebar, and transparent overlay modes from HUD settings, and each mode behaves correctly on macOS/Linux/Windows
  3. When session usage crosses 80% the HUD flashes amber and plays a chime; crossing 90% flashes red (pulsing) and plays a sharper tone; weekly rate-limit threshold triggers equivalent flash; 50% context window shows an informational indicator (no flash, no auto-action)
  4. A user with `api_mode=true` in config sees a running $ total and per-hour burn-rate panel, and can configure $-based alert thresholds; non-API-mode users never see these controls
  5. The user can mute sound alerts per-session without losing visual alerts
  6. The HUD shows a memory graph panel: a phase-flow diagram where phases are clusters, `.md` artifact files are nodes, and clicking a node opens the file content in an inline viewer; the current active phase is highlighted
**Plans**: 7 plans

Plans:
- [ ] 03-00-PLAN.md — Wave 0: vibe-hud Tauri crate scaffold + all Vitest test stubs (Nyquist) + pricing::cost_usd in vibe-core
- [ ] 03-01-PLAN.md — Wave 1: DaemonClient UDS + subscribe_metrics Channel command + system tray + main.rs Tauri builder
- [ ] 03-02-PLAN.md — Wave 2a: Three display modes (sidebar/overlay/menubar) + set_display_mode command + store persistence
- [ ] 03-03-PLAN.md — Wave 2b: Dashboard panels (7 panels) + CostPanel — Svelte 5 components + Dashboard.test.ts + CostPanel.test.ts
- [ ] 03-04-PLAN.md — Wave 3a: Alert system (CSS animations + Web Audio chimes + mute + cost thresholds) + alerts/audio/ContextBar tests
- [ ] 03-05-PLAN.md — Wave 3b: Memory graph panel (Svelte Flow + build_graph + read_artifact_file) + MemoryGraph tests
- [ ] 03-06-PLAN.md — Wave 4: Integration wiring + full test suite green + human verification checkpoint (production DMG)

### Phase 4: Clear Orchestrator
**Goal**: The daemon detects GSD phase boundaries by watching `.planning/` for file writes, presents a countdown confirmation to the user, auto-clears the CC session, takes a memory graph snapshot, and logs every clear event to `clears.jsonl`.
**Depends on**: Phase 3
**Requirements**: GSD-01, DAEM-07, MEM-01, MEM-02, MEM-03, MEM-04, CLEAR-01, CLEAR-02, CLEAR-04, CLEAR-05, CLEAR-06, CLEAR-09, CLEAR-10, CLEAR-11, CLEAR-12, CLEAR-UX-01, CLEAR-UX-02, CLEAR-UX-03
**Success Criteria** (what must be TRUE):
  1. When the daemon starts without `.planning/` present, it exits immediately with a clear error message and GSD install instructions
  2. When `phase_complete` MCP call fires (primary) or a new `XX-VERIFICATION.md` file appears in `.planning/phases/*/` (secondary), the HUD shows: "Phase N complete → clearing in 5s [Enter to clear now / Esc to cancel]"
  3. After the countdown (or Enter press), the CC session is cleared; the HUD confirms "Session cleared — Phase N artifacts saved to memory graph"; the clear event is written to `clears.jsonl` with session_id, timestamp, trigger reason, and graph-snapshot pointer
  4. Pressing Esc during countdown cancels the clear; `user_cancelled` is logged to `clears.jsonl`; the HUD returns to normal state
  5. When a tool is in-flight at phase boundary detection, the clear queues until PostToolUse fires (max 90s wait); if 90s elapses, HUD shows manual `/clear` prompt
  6. The memory graph (MEM-01..04) ingests new phase artifacts from `.planning/phases/*/` on every file write and rebuilds the per-project graph incrementally
**Plans**: TBD

### Phase 5: Distribution
**Goal**: A Claude Code + GSD power user installs Vibe Copilot in under two minutes via the package manager of their choice on any supported platform, with first-run GSD detection guiding setup.
**Depends on**: Phase 4
**Requirements**: DIST-01, DIST-02, DIST-03, DIST-04, DIST-05, DIST-06
**Success Criteria** (what must be TRUE):
  1. Each tagged release on GitHub ships signed binaries for macOS arm64, macOS x86_64, Linux x86_64, and Windows x86_64; macOS binaries are notarized and launch without Gatekeeper warnings
  2. `brew install vibe-copilot/tap/vibe-copilot` installs and runs the daemon on macOS and Linux
  3. `cargo install vibe-copilot` builds and installs successfully from crates.io (with the 8–10 min compile time documented)
  4. The README walks a new user through exactly one line added to `~/.claude/settings.json` to register the MCP server, and the HUD is reachable within 60s of that change
  5. The repository is public on GitHub under MIT with a contribution guide, and the `vibe-phase` skill is packaged as a single markdown file that installs with one file-copy
  6. On first run without GSD detected (no `.planning/` and no `~/.claude/get-shit-done/`), the daemon displays setup instructions and exits cleanly
**Plans**: TBD

## Progress

**Execution Order:**
Phases execute in numeric order: 1 → 2 → 3 → 4 → 5

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 1. Daemon Foundation | 4/4 | Complete | 2026-04-21 |
| 2. MCP Server + vibe-phase Skill | 5/5 | Complete | 2026-04-22 |
| 3. Tauri HUD + Memory Graph | 7/7 | Complete   | 2026-04-23 |
| 4. Clear Orchestrator | 0/TBD | Not started | - |
| 5. Distribution | 0/TBD | Not started | - |

---
*Roadmap created: 2026-04-19*
*Pivoted: 2026-04-22 — Phase 3 reshaped to include memory graph panel; Phase 4 renamed "Clear Orchestrator" (was "Compact Orchestrator"); Phase 5 (AST Pruning) deleted; old Phase 6 renumbered → Phase 5; COMP-* renamed CLEAR-*; MEM-*/VIZ-*/GSD-01 added*
*Granularity: standard (5 phases)*
*Coverage: 55/55 v1 requirements mapped*
*Phase 1 plans created: 2026-04-21*
*Phase 2 plans created: 2026-04-21*
*Phase 3 plans created: 2026-04-22*
