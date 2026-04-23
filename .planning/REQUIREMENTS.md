# Requirements: Vibe Copilot

**Defined:** 2026-04-19
**Pivoted:** 2026-04-22 — reframed as GSD extension (auto-clear + memory graph; AST pruning removed)
**Core Value:** A GSD user finishes a phase, sees the countdown, the session clears cleanly, and the HUD shows the graph of decisions and summaries that carried forward.

## v1 Requirements

### GSD Integration

- [x] **GSD-01**: Daemon refuses to start without `.planning/` directory present; exits with clear error message and install instructions

### Daemon Core

- [x] **DAEM-01**: Daemon process starts and binds a Unix domain socket at `~/.vibe-copilot/daemon.sock` (single socket, session-ID routing)
- [ ] **DAEM-02**: Daemon receives and parses all Claude Code hook payloads: SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PreCompact
- [ ] **DAEM-03**: Daemon maintains per-session state keyed by session ID; session ID is established from SessionStart and is the single source of truth
- [x] **DAEM-04**: Daemon runs as MCP stdio server exposing: `phase_start`, `phase_complete`, `request_compact`, `session_state` tools
- [ ] **DAEM-05**: Daemon tails the Claude Code JSONL transcript and aggregates token counts per turn
- [x] **DAEM-06**: Daemon runs as a persistent background process; CC sessions connect via hooks without requiring daemon restart
- [ ] **DAEM-07**: Daemon logs clear events to `~/.vibe-copilot/history/<session_id>/clears.jsonl` with: session_id, timestamp, trigger reason, graph-snapshot pointer

### Metrics Engine

- [ ] **METR-01**: Computes session usage % (5-hour budget) by polling CC `/status` JSON every 30s, cross-checked against hook token counts
- [ ] **METR-02**: Computes weekly rate-limit % from CC `/status` JSON
- [ ] **METR-03**: Computes context window % filled from JSONL turn-token sums vs. model max
- [ ] **METR-04**: Computes tokens/minute as a rolling 60-second window from hook events (sparkline data)
- [x] **METR-05**: Computes running $ cost (API mode only): token count × model pricing config
- [ ] **METR-06**: Tracks active skill/agent name and elapsed time from PreToolUse payload
- [ ] **METR-07**: Tracks MCP tool in-flight (PreToolUse → PostToolUse delta)
- [x] **METR-08**: Tracks current phase name and number when `phase_start` MCP call received

### HUD Display

- [x] **HUD-01**: Menubar icon mode (default): shows usage % + alert dot in system menubar; click expands full dashboard
- [x] **HUD-02**: Dockable sidebar mode: snaps to screen edge, persistent panel
- [x] **HUD-03**: Transparent overlay mode: semi-transparent, click-through when idle, opaque on alert
- [x] **HUD-04**: Dashboard panels show: session usage bar + time-to-reset, weekly rate-limit bar, context window % + turn count, tokens/min sparkline, active skill/agent + elapsed, MCP tool in flight, current phase
- [x] **HUD-05**: API mode panel shows: running $ total + per-hour burn rate (shown only when user sets api_mode=true in config)
- [x] **HUD-06**: User can switch between display modes via HUD settings

### Memory Graph

- [ ] **MEM-01**: Daemon builds per-project memory graph from `.planning/phases/*/` artifacts: PLAN.md, SUMMARY.md, VERIFICATION.md, CONTEXT.md, RESEARCH.md files become nodes; phase dependency order becomes edges
- [ ] **MEM-02**: Graph also ingests `.planning/STATE.md` and `.planning/ROADMAP.md` as root nodes
- [ ] **MEM-03**: Graph is rebuilt incrementally on every `.planning/` file write (inotify/kqueue watch)
- [ ] **MEM-04**: Graph data is persisted to `~/.vibe-copilot/graph/<project_id>/graph.json` between sessions

### Visualization

- [x] **VIZ-01**: HUD includes a memory graph panel showing phase-flow diagram: phases as clusters, artifact files as nodes within each cluster, edges between phases
- [x] **VIZ-02**: HUD includes a `.md` artifact browser: clicking a node in the graph panel opens the file content in an inline viewer
- [x] **VIZ-03**: Phase-flow diagram highlights the current active phase (from `phase_start` MCP call)

### Alert System

- [x] **ALRT-01**: In-window flash + color shift when session usage reaches 80% (amber) and 90% (red, pulsing)
- [x] **ALRT-02**: In-window flash + color shift when weekly rate-limit reaches 80%/90%
- [x] **ALRT-03**: Informational indicator (no flash, no auto-action) when context window reaches 50% — user decides whether to wait for next phase boundary
- [x] **ALRT-04**: Configurable sound alert: chime at 80%, sharper tone at 90%; user-selectable sound file
- [x] **ALRT-05**: User can mute sound alerts per-session without disabling visual alerts
- [x] **ALRT-06**: User can configure $ cost alert thresholds (API mode only)

### Clear Orchestrator

- [ ] **CLEAR-01**: Daemon detects phase boundary from `phase_complete` MCP call (primary signal)
- [ ] **CLEAR-02**: Daemon detects phase boundary via `.planning/` file-watcher: new `XX-VERIFICATION.md` write triggers secondary detection (for non-MCP sessions)
- [ ] **CLEAR-04**: Daemon triggers emergency checkpoint when session usage crosses 90%
- [ ] **CLEAR-05**: Pre-clear ritual: take graph snapshot before clearing; write snapshot pointer to `clears.jsonl`
- [ ] **CLEAR-06**: Daemon waits up to 90s if a tool is in-flight before executing clear (queues on PostToolUse)
- [ ] **CLEAR-09**: Clear ritual queues if triggered mid-tool-call; fires on PostToolUse
- [ ] **CLEAR-10**: Fallback: if clear conditions aren't met within 90s, surfaces warning in HUD with manual `/clear` prompt
- [ ] **CLEAR-11**: Clear failure shows red banner in HUD with manual `/clear` prompt
- [ ] **CLEAR-12**: Each clear event logged to `clears.jsonl` with: session_id, timestamp, trigger reason, graph-snapshot pointer

### Auto-Clear UX

- [ ] **CLEAR-UX-01**: When phase boundary detected, HUD shows countdown: "Phase N complete → clearing in 5s [Enter to clear now / Esc to cancel]"
- [ ] **CLEAR-UX-02**: Pressing Enter clears immediately; pressing Esc cancels the clear and logs `user_cancelled` to `clears.jsonl`
- [ ] **CLEAR-UX-03**: After successful clear, HUD shows: "Session cleared — Phase N artifacts saved to memory graph"

### Skill

- [x] **SKIL-01**: `vibe-phase` CC skill teaches Claude to call `phase_start(phase_id, description, expected_steps)` at phase start
- [x] **SKIL-02**: `vibe-phase` CC skill teaches Claude to call `phase_complete(phase_id, summary, next_steps)` at phase end
- [x] **SKIL-03**: Skill prompt is self-contained and installable as a single file in `skills/vibe-phase/`

### Distribution

- [ ] **DIST-01**: GitHub Releases with signed binaries: macOS arm64, macOS x86_64, Linux x86_64, Windows x86_64
- [ ] **DIST-02**: Homebrew tap: `brew install vibe-copilot/tap/vibe-copilot`
- [ ] **DIST-03**: `cargo install vibe-copilot` supported
- [ ] **DIST-04**: MCP server registration requires one line added to `~/.claude/settings.json` (documented in README)
- [ ] **DIST-05**: Source MIT-licensed on GitHub with contribution guide
- [ ] **DIST-06**: First-run check: if GSD not detected (no `.planning/` and no `~/.claude/get-shit-done/`), display setup guide before starting

## v2 Requirements

### Advanced Display

- **DISP-01**: Aggregate multi-session dashboard (all active CC sessions in one view)
- **DISP-02**: OS-native notifications (in addition to in-window flash)

### Predictive Intelligence

- **PRED-01**: Predictive clear suggestion: learn per-user burn patterns from session history; show "at this burn rate you'll hit 90% in 12 minutes" projection
- **PRED-02**: Pre-emptive clear suggestion with user-configurable threshold

## v3 Requirements

### Cross-Project Memory

- **MEM-X-01**: Cross-project memory graph: aggregate artifact graph across all GSD projects on the machine
- **MEM-X-02**: Click a graph node to resume that thread in a new CC session (inject SUMMARY.md content as session context)

## Out of Scope

| Feature | Reason |
|---------|--------|
| AST-aware context pruning | Removed — redundant under auto-clear model; GSD `/clear` is the context management primitive at phase boundaries |
| Mid-phase compaction at 50% context | Removed — COMP-03 deleted; GSD workflow handles context via phase-boundary clears |
| Templated `/compact` | Removed — COMP-08 deleted; replaced by `/clear` with countdown UX |
| Text-to-speech alerts | Interruption cost too high; in-window flash + sound is maximally restrained |
| CC plugin registry packaging | Plugin API still maturing; revisit post-stabilization |
| Mobile companion app | Desktop-first; mobile adds distribution complexity without CC use case |
| Team/cloud sync | Data locality is a design constraint; all data stays local |
| Mandarin/translation compression | Was part of AST pruning rationale; entire pruning track removed |
| Transcript viewer / prompt editing | Scope creep; not core to HUD value |
| Gamification (streaks, badges) | Anti-feature; patronizing to power users |
| Multi-agent team support | v2+ at earliest |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| GSD-01 | Phase 4 | Pending |
| DAEM-01 | Phase 1 | Complete |
| DAEM-02 | Phase 1 | Pending |
| DAEM-03 | Phase 1 | Pending |
| DAEM-04 | Phase 2 | Complete |
| DAEM-05 | Phase 1 | Pending |
| DAEM-06 | Phase 1 | Complete |
| DAEM-07 | Phase 4 | Pending |
| METR-01 | Phase 1 | Pending |
| METR-02 | Phase 1 | Pending |
| METR-03 | Phase 1 | Pending |
| METR-04 | Phase 1 | Pending |
| METR-05 | Phase 3 | Complete |
| METR-06 | Phase 1 | Pending |
| METR-07 | Phase 1 | Pending |
| METR-08 | Phase 2 | Complete |
| HUD-01 | Phase 3 | Complete |
| HUD-02 | Phase 3 | Complete |
| HUD-03 | Phase 3 | Complete |
| HUD-04 | Phase 3 | Complete |
| HUD-05 | Phase 3 | Complete |
| HUD-06 | Phase 3 | Complete |
| MEM-01 | Phase 4 | Pending |
| MEM-02 | Phase 4 | Pending |
| MEM-03 | Phase 4 | Pending |
| MEM-04 | Phase 4 | Pending |
| VIZ-01 | Phase 3 | Complete |
| VIZ-02 | Phase 3 | Complete |
| VIZ-03 | Phase 3 | Complete |
| ALRT-01 | Phase 3 | Complete |
| ALRT-02 | Phase 3 | Complete |
| ALRT-03 | Phase 3 | Complete |
| ALRT-04 | Phase 3 | Complete |
| ALRT-05 | Phase 3 | Complete |
| ALRT-06 | Phase 3 | Complete |
| CLEAR-01 | Phase 4 | Pending |
| CLEAR-02 | Phase 4 | Pending |
| CLEAR-04 | Phase 4 | Pending |
| CLEAR-05 | Phase 4 | Pending |
| CLEAR-06 | Phase 4 | Pending |
| CLEAR-09 | Phase 4 | Pending |
| CLEAR-10 | Phase 4 | Pending |
| CLEAR-11 | Phase 4 | Pending |
| CLEAR-12 | Phase 4 | Pending |
| CLEAR-UX-01 | Phase 4 | Pending |
| CLEAR-UX-02 | Phase 4 | Pending |
| CLEAR-UX-03 | Phase 4 | Pending |
| SKIL-01 | Phase 2 | Complete |
| SKIL-02 | Phase 2 | Complete |
| SKIL-03 | Phase 2 | Complete |
| DIST-01 | Phase 5 | Pending |
| DIST-02 | Phase 5 | Pending |
| DIST-03 | Phase 5 | Pending |
| DIST-04 | Phase 5 | Pending |
| DIST-05 | Phase 5 | Pending |
| DIST-06 | Phase 5 | Pending |

**Coverage:**
- v1 requirements: 55 total (GSD 1 + DAEM 7 + METR 8 + HUD 6 + MEM 4 + VIZ 3 + ALRT 6 + CLEAR 12 + SKIL 3 + DIST 6)
- Mapped to phases: 55
- Unmapped: 0 ✓

**Per-phase counts:**
- Phase 1 (Daemon Foundation): 11 requirements
- Phase 2 (MCP + Skill): 5 requirements
- Phase 3 (Tauri HUD + Memory Graph): 15 requirements (HUD-01..06, METR-05, VIZ-01..03, ALRT-01..06 minus ALRT-03 semantics changed to info-only)
- Phase 4 (Clear Orchestrator): 18 requirements (GSD-01, DAEM-07, MEM-01..04, CLEAR-01..12, CLEAR-UX-01..03)
- Phase 5 (Distribution): 6 requirements

---
*Requirements defined: 2026-04-19*
*Pivoted: 2026-04-22 — removed COMP-03, COMP-08, AST-01..05; renamed COMP-* → CLEAR-*; added MEM-01..04, VIZ-01..03, GSD-01, CLEAR-UX-01..03, DIST-06; moved MEM-01/02 from v2 → v1 (per-project scope); Phase 5 deleted (renumbered Distribution → Phase 5)*
