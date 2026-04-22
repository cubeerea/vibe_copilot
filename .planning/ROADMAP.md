# Roadmap: Vibe Copilot

## Overview

Vibe Copilot ships in six phases that follow the data-flow dependency graph. Phase 1 lays all the plumbing — hook receiver, JSONL tailer, metrics aggregator, and daemon socket — so that everything downstream has live session data. Phase 2 adds the MCP stdio server and the `vibe-phase` skill, teaching Claude to actively signal phase boundaries. Phase 3 makes the daemon visible by shipping the Tauri HUD with all three display modes, every dashboard panel, and the full alert system — the product is demo-able at the end of Phase 3. Phase 4 is the wedge: the autonomous compact orchestrator with its pre-compact ritual, templated `/compact`, and failure modes. Phase 5 raises the ceiling with AST-aware pruning for code-heavy sessions. Phase 6 ships signed binaries across macOS/Linux/Windows via Homebrew and `cargo install`, closing the loop on distribution.

## Phases

**Phase Numbering:**
- Integer phases (1, 2, 3): Planned milestone work
- Decimal phases (2.1, 2.2): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

- [ ] **Phase 1: Daemon Foundation** - Hook receiver, JSONL tailer, metrics aggregator, UDS socket — the plumbing everything depends on
- [ ] **Phase 2: MCP Server + vibe-phase Skill** - Expose phase tools over MCP and teach Claude to signal phase boundaries
- [ ] **Phase 3: Tauri HUD + Alerts** - Menubar, sidebar, and overlay modes with every dashboard panel and the alert system
- [ ] **Phase 4: Compact Orchestrator** - Phase detection, pre-compact ritual, templated /compact, failure modes, audit log
- [ ] **Phase 5: AST-Aware Pruning** - tree-sitter integration, touched-node detection, signature collapsing, re-expansion
- [ ] **Phase 6: Distribution** - Signed binaries, Homebrew tap, cargo install, README + skill packaging

## Phase Details

### Phase 1: Daemon Foundation
**Goal**: A persistent Rust daemon receives every Claude Code hook, tails the JSONL transcript, and surfaces per-session metrics ready for display.
**Depends on**: Nothing (first phase)
**Requirements**: DAEM-01, DAEM-02, DAEM-03, DAEM-05, DAEM-06, METR-01, METR-02, METR-03, METR-04, METR-06, METR-07
**Success Criteria** (what must be TRUE):
  1. A user starts a Claude Code session and the daemon binds `~/.vibe-copilot/daemon.sock`, registers the session by ID, and stays alive across subsequent CC sessions
  2. Every Claude Code hook event (SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PreCompact) is parsed and routed to the correct per-session state within 200ms of firing
  3. Running `vibe-copilot --dump <session_id>` prints live metrics: session usage %, weekly rate-limit %, context window %, rolling tokens/min, active tool, active skill/agent — all updating as the CC session progresses
  4. The daemon survives a Claude Code session ending and correctly attaches to a new session without restart
**Plans**: 4 plans

Plans:
- [ ] 01-01-PLAN.md — Cargo workspace scaffold + vibe-core + vibe-ipc types + vibe-hook + vibe-daemon + vibe-cli stubs + CI + nextest
- [ ] 01-02-PLAN.md — UDS ingress (interprocess 2.4.2) + session registry (DashMap) + hook parsing (all 5 types) + per-session actors
- [ ] 01-03-PLAN.md — JSONL tailer (notify-debouncer-mini + offset table) + metrics computation + status poll parser
- [ ] 01-04-PLAN.md — `--dump` CLI + SubscribeDump ingress handler + e2e integration tests + human verification

### Phase 2: MCP Server + vibe-phase Skill
**Goal**: Claude can actively signal phase boundaries via MCP tool calls, and the `vibe-phase` skill teaches it when and how to do so.
**Depends on**: Phase 1
**Requirements**: DAEM-04, METR-08, SKIL-01, SKIL-02, SKIL-03
**Success Criteria** (what must be TRUE):
  1. The daemon runs as an MCP stdio server registered in `~/.claude.json` and exposes four tools: `phase_start`, `phase_complete`, `request_compact`, `session_state`
  2. When Claude calls `phase_start(phase_id, description, expected_steps)` the daemon records the phase and `--dump` shows the current phase name and number immediately
  3. When Claude calls `phase_complete(phase_id, summary, next_steps)` the daemon captures the payload and makes it available to the compact pipeline (even before Phase 4 consumes it)
  4. Installing `skills/vibe-phase/` as a single file in a project causes Claude to call `phase_start` and `phase_complete` at sensible boundaries without further prompting
  5. `request_compact` and `session_state` return a request ID immediately (no call blocks longer than MCP's 60s timeout)
**Plans**: 5 plans

Plans:
- [ ] 02-00-PLAN.md — Wave 0: vibe-mcp crate scaffold + all test stubs (Nyquist) + skills/vibe-phase/SKILL.md
- [ ] 02-01-PLAN.md — Wave 1a: IPC type extensions (vibe-ipc) + Metrics phase fields (vibe-core)
- [ ] 02-02-PLAN.md — Wave 1b: Session actor phase events + ingress McpConnectionMap routing
- [ ] 02-03-PLAN.md — Wave 2: vibe-mcp binary — UdsClient + VibeMcpServer with 4 tools + e2e tests
- [ ] 02-04-PLAN.md — Wave 3: --dump phase output + dump_shows_current_phase test + human checkpoint

### Phase 3: Tauri HUD + Alerts
**Goal**: A user glances at a live HUD — in menubar, sidebar, or overlay mode — and sees every relevant metric plus visual/audio alerts at configured thresholds.
**Depends on**: Phase 2
**Requirements**: HUD-01, HUD-02, HUD-03, HUD-04, HUD-05, HUD-06, METR-05, ALRT-01, ALRT-02, ALRT-03, ALRT-04, ALRT-05, ALRT-06
**Success Criteria** (what must be TRUE):
  1. A user launches Vibe Copilot and sees a menubar icon displaying live session usage %; clicking it expands a dashboard with bars for session usage, weekly rate-limit, context window, tokens/min sparkline, active skill/agent with elapsed time, MCP tool in flight, and current phase
  2. The user can switch between menubar, dockable sidebar, and transparent overlay modes from HUD settings, and each mode behaves correctly on macOS/Linux/Windows
  3. When session usage crosses 80% the HUD flashes amber and plays a chime; crossing 90% flashes red (pulsing) and plays a sharper tone; weekly rate-limit and context-window thresholds trigger equivalent flashes
  4. A user with `api_mode=true` in config sees a running $ total and per-hour burn-rate panel, and can configure $-based alert thresholds; non-API-mode users never see these controls
  5. The user can mute sound alerts per-session without losing visual alerts
**Plans**: TBD

### Phase 4: Compact Orchestrator
**Goal**: The daemon autonomously compacts at clean phase boundaries via a choreographed ritual — pre-compact summary, templated `/compact` with preservation directives, and a full audit log — with safe failure modes.
**Depends on**: Phase 3
**Requirements**: DAEM-07, COMP-01, COMP-02, COMP-03, COMP-04, COMP-05, COMP-06, COMP-07, COMP-08, COMP-09, COMP-10, COMP-11, COMP-12
**Success Criteria** (what must be TRUE):
  1. When Claude calls `phase_complete` (or emits "Phase N complete" as a heuristic fallback), the daemon injects the pre-compact summary prompt via `additionalContext`, waits up to 90s for Claude's plan-mode response, parses the response, and issues a templated `/compact` populated with feature, decisions, constraints, active bug state, file paths, and next 3 steps
  2. A user watching the HUD sees the compact ritual as a visible countdown with a cancel window ("Phase 3 complete → capturing → compacting (12s)"); the compact never fires mid-tool-call (queues on PostToolUse instead)
  3. If no phase boundary fires first, context window crossing 50% triggers compaction; session usage crossing 90% triggers an emergency checkpoint
  4. When Claude doesn't respond within 90s, the daemon runs a generic compact template and surfaces a warning in the HUD; when compaction fails outright, the HUD shows a red banner with a manual `/compact` prompt
  5. Every compact event writes a JSON line to `~/.vibe-copilot/history/<session_id>/compacts.jsonl` containing session_id, timestamp, trigger reason, and all preserved fields
**Plans**: TBD

### Phase 5: AST-Aware Pruning
**Goal**: Code-heavy sessions compress 30–50% without losing semantics — untouched AST nodes collapse to signatures, touched regions stay full-fidelity, and re-references re-expand on demand.
**Depends on**: Phase 4
**Requirements**: AST-01, AST-02, AST-03, AST-04, AST-05
**Success Criteria** (what must be TRUE):
  1. The daemon parses every code file read into context using tree-sitter grammars for the v1 language set (no parse failure ever drops content — failed files pass through untouched)
  2. For the current phase, the daemon identifies the functions/classes being modified plus their immediate callers and callees and keeps those AST nodes full-fidelity
  3. Untouched sibling nodes in the same file collapse to signature-only summaries that remain valid, re-parseable code
  4. When Claude re-references a collapsed node, the daemon re-expands it in the next context window
  5. Measured on code-heavy sessions, AST pruning achieves 30–50% token compression vs. the raw transcript with no observable degradation in Claude's answers
**Plans**: TBD

### Phase 6: Distribution
**Goal**: A Claude Code power user installs Vibe Copilot in under two minutes via the package manager of their choice on any supported platform and follows a single README instruction to register the MCP server.
**Depends on**: Phase 5
**Requirements**: DIST-01, DIST-02, DIST-03, DIST-04, DIST-05
**Success Criteria** (what must be TRUE):
  1. Each tagged release on GitHub ships signed binaries for macOS arm64, macOS x86_64, Linux x86_64, and Windows x86_64; macOS binaries are notarized and launch without Gatekeeper warnings
  2. `brew install vibe-copilot/tap/vibe-copilot` installs and runs the daemon on macOS and Linux
  3. `cargo install vibe-copilot` builds and installs successfully from crates.io (with the 8–10 min compile time documented)
  4. The README walks a new user through exactly one line added to `~/.claude.json` to register the MCP server, and the HUD is reachable within 60s of that change
  5. The repository is public on GitHub under MIT with a contribution guide, and the `vibe-phase` skill is packaged as a single markdown file that installs with one file-copy
**Plans**: TBD

## Progress

**Execution Order:**
Phases execute in numeric order: 1 → 2 → 3 → 4 → 5 → 6

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 1. Daemon Foundation | 4/4 | Complete | 2026-04-21 |
| 2. MCP Server + vibe-phase Skill | 0/5 | Not started | - |
| 3. Tauri HUD + Alerts | 0/TBD | Not started | - |
| 4. Compact Orchestrator | 0/TBD | Not started | - |
| 5. AST-Aware Pruning | 0/TBD | Not started | - |
| 6. Distribution | 0/TBD | Not started | - |

---
*Roadmap created: 2026-04-19*
*Granularity: standard (6 phases)*
*Coverage: 52/52 v1 requirements mapped*
*Phase 1 plans created: 2026-04-21*
*Phase 2 plans created: 2026-04-21*
