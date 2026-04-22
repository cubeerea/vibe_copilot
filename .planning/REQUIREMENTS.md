# Requirements: Vibe Copilot

**Defined:** 2026-04-19
**Core Value:** A CC power user glances at the HUD and trusts the tool to auto-compact cleanly at the next phase boundary — never losing state mid-implementation.

## v1 Requirements

### Daemon Core

- [x] **DAEM-01**: Daemon process starts and binds a Unix domain socket at `~/.vibe-copilot/daemon.sock` (single socket, session-ID routing)
- [ ] **DAEM-02**: Daemon receives and parses all Claude Code hook payloads: SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PreCompact
- [ ] **DAEM-03**: Daemon maintains per-session state keyed by session ID; session ID is established from SessionStart and is the single source of truth
- [x] **DAEM-04**: Daemon runs as MCP stdio server exposing: `phase_start`, `phase_complete`, `request_compact`, `session_state` tools
- [ ] **DAEM-05**: Daemon tails the Claude Code JSONL transcript and aggregates token counts per turn
- [x] **DAEM-06**: Daemon runs as a persistent background process; CC sessions connect via hooks without requiring daemon restart
- [ ] **DAEM-07**: Daemon logs compact events to `~/.vibe-copilot/history/<session_id>/compacts.jsonl`

### Metrics Engine

- [ ] **METR-01**: Computes session usage % (5-hour budget) by polling CC `/status` JSON every 30s, cross-checked against hook token counts
- [ ] **METR-02**: Computes weekly rate-limit % from CC `/status` JSON
- [ ] **METR-03**: Computes context window % filled from JSONL turn-token sums vs. model max
- [ ] **METR-04**: Computes tokens/minute as a rolling 60-second window from hook events (sparkline data)
- [ ] **METR-05**: Computes running $ cost (API mode only): token count × model pricing config
- [ ] **METR-06**: Tracks active skill/agent name and elapsed time from PreToolUse payload
- [ ] **METR-07**: Tracks MCP tool in-flight (PreToolUse → PostToolUse delta)
- [x] **METR-08**: Tracks current phase name and number when `phase_start` MCP call received

### HUD Display

- [ ] **HUD-01**: Menubar icon mode (default): shows usage % + alert dot in system menubar; click expands full dashboard
- [ ] **HUD-02**: Dockable sidebar mode: snaps to screen edge, persistent panel
- [ ] **HUD-03**: Transparent overlay mode: semi-transparent, click-through when idle, opaque on alert
- [ ] **HUD-04**: Dashboard panels show: session usage bar + time-to-reset, weekly rate-limit bar, context window % + turn count, tokens/min sparkline, active skill/agent + elapsed, MCP tool in flight, current phase
- [ ] **HUD-05**: API mode panel shows: running $ total + per-hour burn rate (shown only when user sets api_mode=true in config)
- [ ] **HUD-06**: User can switch between display modes via HUD settings

### Alert System

- [ ] **ALRT-01**: In-window flash + color shift when session usage reaches 80% (amber) and 90% (red, pulsing)
- [ ] **ALRT-02**: In-window flash + color shift when weekly rate-limit reaches 80%/90%
- [ ] **ALRT-03**: In-window flash when context window reaches 50%
- [ ] **ALRT-04**: Configurable sound alert: chime at 80%, sharper tone at 90%; user-selectable sound file
- [ ] **ALRT-05**: User can mute sound alerts per-session without disabling visual alerts
- [ ] **ALRT-06**: User can configure $ cost alert thresholds (API mode only)

### Phase-Aware Compaction

- [ ] **COMP-01**: Daemon detects phase boundary from `phase_complete` MCP call (primary signal)
- [ ] **COMP-02**: Daemon detects phase boundary via heuristic fallback: plan-mode output matching `"Phase N complete"` pattern
- [ ] **COMP-03**: Daemon triggers compaction when context window crosses 50% (if no phase boundary fires first)
- [ ] **COMP-04**: Daemon triggers emergency checkpoint when session usage crosses 90%
- [ ] **COMP-05**: Pre-compact ritual: inject summary prompt into CC via hook `additionalContext`: "I'm about to compact. Enter plan mode and summarize our exact progress and the next 3 specific steps."
- [ ] **COMP-06**: Daemon waits up to 90s for Claude's plan-mode response; advances on response event (not wall-clock polling)
- [ ] **COMP-07**: Daemon parses plan-mode response and extracts: feature, architectural decisions, constraints, active bug state, file paths, next 3 steps
- [ ] **COMP-08**: Daemon issues templated `/compact` with preservation fields populated from parsed response
- [ ] **COMP-09**: Compact ritual queues if injection arrives mid-tool-call; fires on PostToolUse
- [ ] **COMP-10**: Fallback: if Claude doesn't respond within 90s, runs generic compact template and logs warning in HUD
- [ ] **COMP-11**: Compact failure shows red banner in HUD with manual `/compact` prompt
- [ ] **COMP-12**: Each compact event logged to `compacts.jsonl` with: session_id, timestamp, trigger reason, preserved fields

### Context Management (AST Pruning)

- [ ] **AST-01**: Daemon parses code files read into context using tree-sitter grammars
- [ ] **AST-02**: Daemon identifies AST nodes touched by current phase (functions/classes being modified + immediate callers/callees)
- [ ] **AST-03**: Daemon collapses untouched sibling nodes into signature-only summaries
- [ ] **AST-04**: Daemon re-expands collapsed nodes when Claude re-references them
- [ ] **AST-05**: AST pruning achieves 30–50% compression on code-heavy sessions without breaking code semantics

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

## v2 Requirements

### Advanced Display

- **DISP-01**: Aggregate multi-session dashboard (all active CC sessions in one view)
- **DISP-02**: OS-native notifications (in addition to in-window flash)

### Predictive Intelligence

- **PRED-01**: Predictive compaction: learn per-user burn patterns from session history; show "at this burn rate you'll hit 90% in 12 minutes" projection
- **PRED-02**: Pre-emptive compact suggestion with user-configurable threshold

### Cross-Session Memory

- **MEM-01**: Cross-session graph of files/skills/MCP tools touched across past sessions
- **MEM-02**: Click a graph node to resume that thread in a new CC session

## Out of Scope

| Feature | Reason |
|---------|--------|
| Text-to-speech alerts | Interruption cost too high; in-window flash + sound is maximally restrained |
| CC plugin registry packaging | Plugin API still maturing; revisit post-stabilization |
| Mobile companion app | Desktop-first; mobile adds distribution complexity without CC use case |
| Team/cloud sync | Data locality is a design constraint; all session data stays local |
| Mandarin/translation compression | BPE tokenizer inflates CJK; AST pruning is the real win (see PRD Appendix A) |
| Transcript viewer / prompt editing | Scope creep; not core to HUD value |
| Gamification (streaks, badges) | Anti-feature; patronizing to power users |
| Multi-agent team support | v2+ at earliest |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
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
| METR-05 | Phase 3 | Pending |
| METR-06 | Phase 1 | Pending |
| METR-07 | Phase 1 | Pending |
| METR-08 | Phase 2 | Complete |
| HUD-01 | Phase 3 | Pending |
| HUD-02 | Phase 3 | Pending |
| HUD-03 | Phase 3 | Pending |
| HUD-04 | Phase 3 | Pending |
| HUD-05 | Phase 3 | Pending |
| HUD-06 | Phase 3 | Pending |
| ALRT-01 | Phase 3 | Pending |
| ALRT-02 | Phase 3 | Pending |
| ALRT-03 | Phase 3 | Pending |
| ALRT-04 | Phase 3 | Pending |
| ALRT-05 | Phase 3 | Pending |
| ALRT-06 | Phase 3 | Pending |
| COMP-01 | Phase 4 | Pending |
| COMP-02 | Phase 4 | Pending |
| COMP-03 | Phase 4 | Pending |
| COMP-04 | Phase 4 | Pending |
| COMP-05 | Phase 4 | Pending |
| COMP-06 | Phase 4 | Pending |
| COMP-07 | Phase 4 | Pending |
| COMP-08 | Phase 4 | Pending |
| COMP-09 | Phase 4 | Pending |
| COMP-10 | Phase 4 | Pending |
| COMP-11 | Phase 4 | Pending |
| COMP-12 | Phase 4 | Pending |
| AST-01 | Phase 5 | Pending |
| AST-02 | Phase 5 | Pending |
| AST-03 | Phase 5 | Pending |
| AST-04 | Phase 5 | Pending |
| AST-05 | Phase 5 | Pending |
| SKIL-01 | Phase 2 | Complete |
| SKIL-02 | Phase 2 | Complete |
| SKIL-03 | Phase 2 | Complete |
| DIST-01 | Phase 6 | Pending |
| DIST-02 | Phase 6 | Pending |
| DIST-03 | Phase 6 | Pending |
| DIST-04 | Phase 6 | Pending |
| DIST-05 | Phase 6 | Pending |

**Coverage:**
- v1 requirements: 52 total (DAEM 7 + METR 8 + HUD 6 + ALRT 6 + COMP 12 + AST 5 + SKIL 3 + DIST 5)
- Mapped to phases: 52
- Unmapped: 0 ✓

**Per-phase counts:**
- Phase 1 (Daemon Foundation): 11 requirements
- Phase 2 (MCP + Skill): 5 requirements
- Phase 3 (Tauri HUD + Alerts): 13 requirements
- Phase 4 (Compact Orchestrator): 13 requirements
- Phase 5 (AST Pruning): 5 requirements
- Phase 6 (Distribution): 5 requirements

---
*Requirements defined: 2026-04-19*
*Last updated: 2026-04-19 after roadmap creation — coverage count corrected to 52*
