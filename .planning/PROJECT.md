# Vibe Copilot

## What This Is

Vibe Copilot is an open-source companion app for Claude Code power users that provides a live HUD showing real-time session usage, context window consumption, agent/skill activity, and burn rate — without breaking flow. It also orchestrates phase-aware compaction autonomously at clean phase boundaries so long-running sessions don't lose important state mid-implementation.

## Core Value

A CC power user glances at the HUD and trusts the tool to auto-compact cleanly at the next phase boundary — never losing state mid-implementation.

## Requirements

### Validated

(None yet — ship to validate)

### Active

- [ ] Live HUD with three display modes: menubar icon, dockable sidebar, transparent overlay
- [ ] Real-time panels: session usage, weekly rate-limit, cost (API mode), tokens/min, context window, active skill/agent, MCP tool in flight, current phase
- [ ] Alert system: 80%/90% session and weekly, 50% context window — in-window flash + configurable sound
- [ ] Phase-aware autonomous compaction: pre-compact ritual, plan-mode summary capture, templated /compact
- [ ] Phase detection via MCP tool calls (`phase_complete`) with fallback heuristic
- [ ] Context management: AST-aware pruning (30-50% compression on code-heavy sessions)
- [ ] MCP server exposing: phase_start, phase_complete, request_compact, session_state
- [ ] Hook receiver: SessionStart, UserPromptSubmit, PreToolUse/PostToolUse, PreCompact
- [ ] Per-session socket binding at `~/.vibe-copilot/sessions/<session_id>.sock`
- [ ] Compact event logging to `~/.vibe-copilot/history/<session_id>/compacts.jsonl`
- [ ] `vibe-phase` CC skill that teaches Claude to call phase_start/complete
- [ ] Distribution: GitHub Releases (macOS arm64/x86_64, Linux x86_64, Windows x86_64), Homebrew tap, cargo install

### Out of Scope

- OS-native notifications — v2 (in-window flash + sound only for v1)
- Text-to-speech alerts — v2
- Aggregate multi-session dashboard — v2
- Predictive compaction — v2
- Cross-session memory graph — v3
- CC plugin registry packaging — revisit after plugin API stabilizes
- Mobile companion app — not planned
- Team/cloud sync — not planned
- Mandarin compression — dropped (BPE tokenizer inflates CJK count; AST pruning is the real win)

## Context

- Target users: CC Max-plan users hitting 5-hour/weekly limits; API-mode users who care about $ cost; agent/skill builders wanting deep telemetry
- Architecture: Single Rust binary (daemon) + Tauri HUD. Daemon binds to CC via hooks (passive) and MCP stdio server (active signals). HUD discovers sessions by scanning `~/.vibe-copilot/sessions/`.
- Multi-session in v1: per-session HUD pop-ups only. Each CC session spawns its own HUD process.
- Prior art: aider's repomap (AST ranking), `rmcp` crate for MCP Rust server, Tauri v2 starter for menubar apps
- Architecture alternatives rejected: hooks-only (unreliable phase detection), CC plugin + sidecar (couples to unstable plugin API), pure JSONL observer (can't trigger compact)

## Constraints

- **Tech Stack**: Rust daemon + Tauri v2 HUD (React or Svelte UI) — chosen for performance, cross-platform binary distribution, and system tray/menubar access
- **Architecture**: MCP + hooks hybrid — the only approach enabling Claude to actively signal phase boundaries
- **Distribution**: Must ship signed binaries for macOS arm64/x86_64, Linux x86_64, Windows x86_64
- **Data locality**: All session history stays local. Session-history JSONL + compact logs must be retained and structured for future graph builder (v2)
- **Per-session binding**: Daemon opens `~/.vibe-copilot/sessions/<session_id>.sock` per session

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| MCP + hooks hybrid architecture | Only approach enabling Claude to actively signal phase boundaries; hooks-only is unreliable, CC plugin API unstable | — Pending |
| Rust single binary daemon | Performance, cross-platform distribution, system-level integration | — Pending |
| Tauri v2 for HUD | Native menubar access, small binary, webview UI flexibility | — Pending |
| Phase detection via MCP `phase_complete` call | Primary signal is reliable; fallback heuristic (`"Phase N complete"` pattern) handles non-MCP sessions | — Pending |
| AST-aware pruning over Mandarin compression | BPE tokenizer actually inflates CJK; AST pruning targets the real problem | — Pending |
| Per-session HUD process (not aggregate) | Simpler v1 architecture; aggregate view deferred to v2 | — Pending |

---
*Last updated: 2026-04-19 after initialization*
