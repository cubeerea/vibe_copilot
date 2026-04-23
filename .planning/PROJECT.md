# Vibe Copilot

## What This Is

Vibe Copilot is a GSD extension that watches your `.planning/` tree, auto-clears the CC session after each GSD phase completes, and shows a live memory graph of the `.md` artifacts that bridge phases — so you can see exactly what knowledge survived the clear.

## Core Value

A GSD user finishes a phase, sees the countdown, the session clears cleanly, and the HUD shows the graph of decisions and summaries that carried forward — no state lost, no manual `/clear` dance.

## Requirements

### Validated

(None yet — ship to validate)

### Active

- [ ] Live HUD with three display modes: menubar icon, dockable sidebar, transparent overlay
- [ ] Real-time panels: session usage, weekly rate-limit, cost (API mode), tokens/min, context window, active skill/agent, MCP tool in flight, current phase
- [ ] Alert system: 80%/90% session and weekly — in-window flash + configurable sound; 50% context window = info-only (no auto-action)
- [ ] Auto-clear orchestrator: detects phase boundary via `.planning/` file-watcher, shows countdown confirmation ("Clearing in 5s [Enter / Esc]"), executes `/clear`, logs to `clears.jsonl`
- [ ] Phase detection via `phase_complete` MCP tool call (primary) + `.planning/VERIFICATION.md` file write (secondary)
- [ ] Memory graph: per-project graph of `.md` artifacts from `.planning/phases/*/` — nodes are SUMMARY.md, PLAN.md, VERIFICATION.md files; edges are phase dependencies
- [ ] Memory graph HUD panel: phase-flow diagram + `.md` artifact browser in Tauri HUD
- [ ] GSD hard dependency: daemon refuses to start without `.planning/` directory present; first-run detection exits with clear error message
- [ ] MCP server exposing: `phase_start`, `phase_complete`, `request_compact` (→ renamed `request_clear` in Phase 4), `session_state`
- [ ] Hook receiver: SessionStart, UserPromptSubmit, PreToolUse/PostToolUse, PreCompact
- [ ] Per-session socket binding at `~/.vibe-copilot/daemon.sock` (session-ID routing)
- [ ] Clear event logging to `~/.vibe-copilot/history/<session_id>/clears.jsonl`
- [ ] `vibe-phase` CC skill that teaches Claude to call phase_start/complete
- [ ] Distribution: GitHub Releases (macOS arm64/x86_64, Linux x86_64, Windows x86_64), Homebrew tap, cargo install; first-run GSD detection

### Out of Scope

- OS-native notifications — v2 (in-window flash + sound only for v1)
- Text-to-speech alerts — v2
- Aggregate multi-session dashboard — v2
- Predictive compaction — v2
- Cross-project memory graph — v3 (v1 is per-project only, reads `.planning/phases/*/`)
- Cross-session memory graph (click node to resume) — v3
- CC plugin registry packaging — revisit after plugin API stabilizes
- Mobile companion app — not planned
- Team/cloud sync — not planned
- AST-aware context pruning — removed; redundant under auto-clear model (GSD `/clear` handles context at every phase boundary)

## Context

- Target users: CC Max-plan users running GSD workflows who want automatic phase-boundary clears + a visual memory graph of their phase artifacts
- Architecture: Single Rust daemon + Tauri v2 HUD. Daemon binds to CC via hooks (passive) and MCP stdio server (active signals). Daemon watches `.planning/` for file writes to detect phase completions. HUD discovers sessions by scanning `~/.vibe-copilot/`.
- GSD dependency: Hard. Daemon exits on startup if `.planning/` is absent. README documents install order: GSD first, then vibe-copilot.
- Multi-session in v1: per-session HUD processes only. Each CC session spawns its own HUD process.
- Prior art: aider's repomap (graph of touched files), `rmcp` crate for MCP Rust server, Tauri v2 starter for menubar apps, GSD's `.planning/phases/*/` artifact layout

## Constraints

- **Tech Stack**: Rust daemon + Tauri v2 HUD (React or Svelte UI) — chosen for performance, cross-platform binary distribution, and system tray/menubar access
- **Architecture**: MCP + hooks hybrid — the only approach enabling Claude to actively signal phase boundaries
- **GSD-native**: Hard dependency on `.planning/` directory. Exit code on missing `.planning/` at startup.
- **Distribution**: Must ship signed binaries for macOS arm64/x86_64, Linux x86_64, Windows x86_64
- **Data locality**: All session history stays local. Clear logs + graph data never leave the machine.
- **Auto-clear UX**: Countdown confirmation ("Clearing in 5s [Enter / Esc]") — user always has an escape window

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| MCP + hooks hybrid architecture | Only approach enabling Claude to actively signal phase boundaries; hooks-only is unreliable, CC plugin API unstable | Implemented Phase 1–2 |
| Rust single binary daemon | Performance, cross-platform distribution, system-level integration | Implemented Phase 1–2 |
| Tauri v2 for HUD | Native menubar access, small binary, webview UI flexibility | Pending Phase 3 |
| Phase detection via MCP `phase_complete` + `.planning/` file-watcher | Primary signal is reliable; file-watcher is secondary for non-MCP sessions | Pending Phase 4 |
| Auto-clear over auto-compact | GSD manages context at phase boundaries via `/clear`; mid-phase compaction is redundant under GSD workflow | Decided 2026-04-22 |
| GSD hard dependency | vibe-copilot is a GSD extension — not a standalone tool. Refusing to start without `.planning/` prevents silent degraded-mode footgun | Decided 2026-04-22 |
| Auto-clear UX: countdown confirmation | "Clearing in 5s [Enter / Esc]" preserves user control while defaulting to automation | Decided 2026-04-22 |
| Memory graph v1: per-project only | Reads `.planning/phases/*/` artifacts. Cross-project graph deferred to v3 — per-project is the highest-value case and avoids multi-repo discovery complexity | Decided 2026-04-22 |
| Phase 5 (AST pruning) deleted | Under auto-clear model, mid-phase pruning is redundant. GSD `/clear` is the context management primitive. | Decided 2026-04-22 |
| Pivot 2026-04-22 | Reframed vibe-copilot from standalone CC companion → GSD extension. 8 decisions locked: GSD hard dep, auto-clear UX, memory graph scope, keep project name, Phase 5 deleted, Phase 3 reshaped, Phase 4 renamed, COMP-* → CLEAR-*. | Decided 2026-04-22 |

---
*Last updated: 2026-04-22 — Pivot: reframed as GSD extension (auto-clear + memory graph)*
