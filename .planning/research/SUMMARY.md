# Project Research Summary

**Project:** Vibe Copilot — Rust daemon + Tauri v2 HUD companion for Claude Code
**Domain:** Native desktop companion app with autonomous compaction orchestration
**Researched:** 2026-04-19
**Confidence:** MEDIUM-HIGH

## Executive Summary

Vibe Copilot is a native desktop companion HUD for Claude Code that solves two distinct problems: passive session visibility (token burn rate, context fill, rate-limit status) and active compaction orchestration (phase-aware autonomous `/compact` with preservation directives). The product lives in a market that crystallized in early 2026 — terminal statuslines (Claude HUD, ccstatusline), CLI analyzers (ccusage), and cross-device dashboards all exist. None of them are native desktop apps with autonomous compaction. The defensible wedge is phase-aware autonomous compaction: MCP-signaled phase boundaries triggering a choreographed compact ritual that captures pre-compact summaries, injects preservation directives, and logs audit trails. Nothing else in the ecosystem does this.

The recommended architecture is a long-running Rust daemon that owns all CC session state, paired with a Tauri v2 app that renders a Svelte 5 HUD. The daemon is the single source of truth and must be independently installable (Homebrew, `cargo install`) without the Tauri app — this keeps the headless power-user path first-class. The Tauri app launches the daemon as a sidecar and consumes its stdout as a JSONL event stream. All CC integration happens through two CC-native channels: hooks (for event observation and `additionalContext` injection) and MCP stdio servers (for phase signaling and compact orchestration). No CC internals are touched; the integration surface is narrow and documented.

The top risks are architectural, not technical: (1) the compact orchestrator has a critical race condition if it fires mid-tool-call — this needs a correct `active_tool_calls` counter before any autonomous compact can be trusted; (2) session ID must be correlated across three independent streams (hooks, MCP, JSONL) and drift here silently breaks every metric; (3) Tauri's transparent window mode is broken in bundled builds on macOS and must be tested against a DMG, not dev mode. The stack is well-chosen and high-confidence. The biggest implementation risk is the compact FSM, not the plumbing.

---

## Key Findings

### Recommended Stack

The daemon and Tauri app live in one Rust workspace with a virtual root manifest and flat `crates/` layout. The daemon composes six internal crates: `vibe-core` (shared types), `vibe-ipc` (protocol enums shared with Tauri), `vibe-ast` (tree-sitter pruning), `vibe-mcp` (MCP server via rmcp), `vibe-hooks` (Axum hook receiver), and `vibe-daemon` (binary). The `src-tauri/` crate and `ui/` SvelteKit tree sit alongside. IPC contract changes are compile-time-checked across the daemon/HUD boundary via the shared `vibe-ipc` crate.

**Core technologies:**
- `tokio 1.40+` — async runtime; required by every major dep
- `rmcp 1.3.x` — official MCP Rust SDK (stdio transport); pin exact minor, re-verify API before Phase 2 starts (0.x to 1.x break in early 2026)
- `axum 0.7+` — HTTP server for CC hook receiver; bound to 127.0.0.1 only, not 0.0.0.0
- `interprocess 2.4.2` — cross-platform local sockets (UDS on macOS/Linux, named pipes on Windows); choose before writing any socket code
- `notify 6.1+` + `linemux 0.3+` — cross-platform FS events + async JSONL tailing with offset tracking
- `tree-sitter 0.22+` via `tree-sitter-language-pack` — incremental AST parsing; use the pack crate to avoid grammar version drift
- `tauri 2.10.x` — menubar, transparent overlay, sidecar management; features `["tray-icon", "macos-private-api"]`
- `Svelte 5` + `SvelteKit 2` (static adapter) + `Tailwind 4` — HUD frontend; Svelte wins over React on bundle size (1.6 KB vs 42 KB runtime)
- `tracing` + `tracing-subscriber` configured stderr-only — stdout is the MCP JSON-RPC channel and must never be written to

**Critical version/naming notes:**
- Tauri `system-tray` feature was renamed to `tray-icon` in v2; old configs silently fail
- Do not follow rmcp 0.x blog post examples; the 1.x API is materially different
- Use `tree-sitter-language-pack` over individual grammar crates to avoid dep-resolution failures and 10-min cc compile times on `cargo install`

### Expected Features

**Must have (table stakes) — users leave without these:**
- Context window % with color bar (green/yellow/red at 60%/80%/90%)
- Session and weekly rate-limit usage (5-hour window + weekly cap — #1 Max-plan pain point per GitHub issues and MacRumors coverage March 2026)
- Token burn rate sparkline (trend matters more than a single number)
- Cost display (toggled by auth mode: API key vs subscription)
- Active tool-call indicator (spinner during, aggregate after)
- Configurable threshold alerts at 80%/90% with flash + sound + snooze/dismiss
- Menubar mode as default display
- Manual compact trigger button
- Compact event log (`compacts.jsonl`)
- Zero-config install (auto-register CC hooks on first run, HUD reachable within 60s)

**Should have (differentiators — the product wedge):**
- Autonomous compaction at phase boundaries via MCP `phase_complete` signal
- Pre-compact ritual UI (visible countdown, cancel window, "Phase 3 complete → capturing → compacting (12s)")
- Pre-compact state extraction (plan-mode summary injection, 90s wait, parse, feed to template)
- Templated `/compact` with preservation directives (decisions, constraints, bug state, file paths)
- Phase-detection heuristic fallback (regex on assistant messages when MCP is not active, opt-in)
- Time-to-limit projection ("at current burn rate, 80% in 47 min")
- Dockable sidebar mode
- Transparent click-through overlay mode

**Defer to v1.1+:**
- AST-aware context pruning (high complexity; do it right or skip it)
- Agent/skill telemetry (tool heatmap, per-subagent token accounting, skill invocation timeline)
- Compact replay viewer
- Session retrospective card

**Defer to v2 (per PRD):**
- Predictive ML compaction
- Cross-session memory graph
- Multi-session aggregate dashboard
- OS-native notifications / TTS alerts
- Cross-agent support (Cursor, Codex)

**Explicit anti-features — never build:**
- Full conversation transcript viewer (CC's `/resume` does this better)
- Prompt editing from HUD (duplicates `/rewind`, creates scope creep)
- Gamification / streaks / scoring
- Plugin API in v1 (ccstatusline carries the compat burden; we should not repeat that)
- Inline chat / AI commentary (burns tokens about token usage)

### Architecture Approach

One long-running daemon process owns all CC session state. CC connects via: a hook wrapper binary exec'd per event, and an MCP stdio server spawned as a child process per session. The Tauri app launches the daemon as a sidecar and consumes its stdout as a JSONL event stream. Internally, a single UDS at `~/.vibe-copilot/daemon.sock` (or named pipe on Windows) receives all messages; a `session_id` field routes to per-session actor tasks. A `tokio::sync::broadcast` channel fans out metric snapshots to the HUD bridge at rate-limited 10 Hz.

**Major components:**
1. **Hook wrapper** (`vibe-hook`) — exec'd by CC per event; must always exit 0 within 200ms; writes payload to daemon UDS and returns `additionalContext` on stdout
2. **MCP stdio server** (`vibe-mcp`) — spawned as CC's child; tools: `phase_start`, `phase_complete`, `request_compact`, `session_state`; all long-running ops return a request ID immediately (never block >30s — MCP enforces 60s timeout)
3. **Session registry + per-session actors** — `DashMap<Uuid, mpsc::Sender<SessionEvent>>`; each actor holds a typestate compact FSM and metrics ring buffers
4. **Compact orchestrator FSM** — typestate (`Idle → PhaseCompleteSignaled → SummaryInjected → WaitingForPlan → CompactTemplated → Compacting → Idle`); advances on events not wall-clock polls; fires only when `active_tool_calls == 0`
5. **JSONL tailer** — `notify` watcher + byte-offset table; tails `~/.claude/projects/**/*.jsonl`; persists offsets across daemon restarts; debounced 100ms
6. **Metrics aggregator** — three `VecDeque<Sample>` rings per session (1s/60s/500ms resolution); O(1) HUD reads
7. **HUD bridge** — coalesces broadcast events into one JSONL line per 100ms tick on sidecar stdout
8. **Tauri HUD** — Svelte 5 panels consuming `hud://tick` events; three window modes

**Key architecture decision requiring sign-off:** The PRD draft suggests per-session UDS sockets. Research recommends against this (race on SessionStart, stale-socket cleanup on crash, hooks are short-lived exec — no persistent connection to reuse). Recommend single `daemon.sock` with `session_id` routing. Needs explicit confirmation before daemon IPC layer is built.

**Fundamental constraint discovered:** Hooks return `additionalContext` that Claude reads as natural language. They cannot directly trigger CC slash commands. Autonomous `/compact` requires Claude to execute the command — the compact orchestrator instructs Claude via injected text, or relies on the `vibe-phase` skill. This is a limit of the hook API, not a bug. Must be tested live before the FSM is architected.

### Critical Pitfalls

1. **Compact fires mid-tool-call (race condition)** — Track `active_tool_calls = PreToolUse_count - PostToolUse_count`; only fire compact when counter is 0. Abort on user input during 90s wait and on concurrent `PreCompact` detection. Add idempotency key per compact. This is the single highest-risk feature — invest the most test budget here.

2. **Session ID drifts across three streams** — Use `SessionStart` hook as the single source of truth for `session_id` + `transcript_path`. Every MCP tool takes `session_id` as a required parameter. Write a per-session heartbeat log every 30s; add an `Inconsistent` UI state for when streams disagree.

3. **Transparent overlay breaks in bundled macOS DMG** — Works in `tauri dev`, fails after bundling (tauri#13415). Test overlay mode in production-bundled DMG before declaring it complete. Add CI screenshot test on packaged binary. Have a fallback: frameless opaque window with vibrancy blur.

4. **Windows IPC must be decided before any socket code is written** — `std::os::unix::net` does not exist on Windows; `tokio::net::UnixListener` is not stable on Windows. Use `interprocess 2.4.2` from day one. Include Windows in CI from day one, not day 4.

5. **macOS notarization rejects unsigned sidecar binaries** — Every binary in `Contents/MacOS/` must be individually codesigned with `--options runtime` (tauri#11992). Cleaner path: install daemon separately (Homebrew/`cargo install`); Tauri app discovers it. Start Apple Developer Program enrollment before Phase 9 — processing takes days.

**Also notable:**
- Hooks are best-effort (anthropics/claude-code#6305): `active_tool_calls` counter must self-heal from JSONL ground truth, not trust hook deltas
- `PreCompact` may not fire for manual `/compact` (anthropics/claude-code#13572): cross-check via transcript shrinkage
- MCP tool calls time out at 60s: `request_compact` must return a `request_id` immediately
- Grammar version drift: use `tree-sitter-language-pack`; cap to 6 languages for v1
- `cargo install` takes 8-10 min with full dep tree: document as dev path; Homebrew is primary

---

## Implications for Roadmap

Research suggests a 9-phase build order driven by data-flow dependencies, architecture component boundaries, and pitfall phase mappings.

### Phase 1: Daemon Skeleton + Hook Infrastructure
**Rationale:** Everything depends on the daemon being alive and hooks delivering. This establishes the IPC transport choice (irreversible) and the end-to-end smoke path before any UI.
**Delivers:** Daemon binary; UDS/named-pipe IPC on all three platforms; SessionStart → hook → daemon → ack round-trip proven; hook shim exit-0 contract codified
**Avoids:** Windows IPC pitfall (Pitfall 2) — interprocess chosen before any socket code
**Research flag:** Standard patterns; no research phase needed

### Phase 2: MCP Stdio Server + Session Registry
**Rationale:** Phase signals are the primary compaction mechanism. The actor registry must exist before business logic. MCP timeout behavior must be locked in before anything blocks on it.
**Delivers:** `phase_start/complete/request_compact/session_state` tools; per-session actor scaffolding; registry routing by `session_id`
**Avoids:** MCP tool timeout (Pitfall 18) — all long-running ops return immediately with a request ID
**Research flag:** Re-verify `rmcp` 1.3.x API at phase start before building tool surface

### Phase 3: JSONL Tailer + Metrics Aggregator
**Rationale:** All meaningful HUD data (token counts, burn rate, context %) comes from transcript parsing. Must exist before the HUD has anything to display. Build and validate data integrity via CLI smoke test before wiring to UI.
**Delivers:** Live ring-buffer metrics per session; `--dump` CLI mode for data validation
**Avoids:** Cross-platform tail semantics (Pitfall 10) — notify + byte-offset reads; token count source-of-truth documented (Pitfall 9)
**Research flag:** JSONL schema is community-documented, not official. Parse a live session before writing the tailer. Build schema validator at parse boundary (log-and-skip, not crash).

### Phase 4: Tauri HUD Shell + Menubar Mode
**Rationale:** Phases 1-3 prove the data pipeline. Phase 4 makes it visible. Menubar mode is the default and simplest display mode; de-risks Tauri integration before overlay complexity.
**Delivers:** Tray icon with live metrics popover; sidecar launch + stdout JSONL consumption; proves full end-to-end pipe
**Avoids:** LSUIElement + NSStatusItem retention (Pitfall 12); Tauri IPC large-payload overhead (Pitfall 11) — Channel API + deltas from day one
**Research flag:** Standard Tauri patterns; no research phase needed

### Phase 5: Alert System + All HUD Panels + Additional Display Modes
**Rationale:** With the HUD shell working, all panels and alerts are incremental. Completing this before the compact FSM means the product is shippable as a useful alpha (metrics alone solve half the PRD value). Also provides a proper test harness for Phase 6.
**Delivers:** All telemetry panels (session %, weekly rate-limit, burn rate sparkline, tool-in-flight, phase badge, todo progress); threshold alerts with flash + sound + snooze; sidebar and overlay window modes
**Avoids:** Transparent window DMG bug (Pitfall 1) — test overlay in bundled DMG before closing phase; WebView memory creep (Pitfall 16) — SVG primitives only, no chart libs, explicit unlisten
**Research flag:** Wayland click-through and Linux GNOME tray support need empirical testing, not just docs

### Phase 6: Compact Orchestrator FSM
**Rationale:** The product's primary differentiator and highest-risk feature. Build only after Phase 5 delivers a verifiable HUD usable as a test harness. Needs Phases 1-3 solid before the FSM can be trusted.
**Delivers:** Typestate FSM; pre-compact ritual UI with cancel window; additionalContext injection for summary prompts; compact event log; integration test harness driving mock CC sessions through the full ritual
**Avoids:** Mid-tool-call compact race (Pitfall 3) — active_tool_calls counter, user-interrupt abort, idempotency key; PreCompact observation (Pitfall 13) — pure observation, never blocking
**Research flag:** NEEDS LIVE TEST before FSM is architected — does `additionalContext` injection cause Claude to actually execute `/compact`, or does it render as plain text? Answer determines the FSM design. Have a fallback design ready (HUD prompts user manually) if autonomous invocation is blocked.

### Phase 7: Phase Detection Heuristic Fallback
**Rationale:** The MCP-driven path is primary. The heuristic extends phase-awareness to users not running the vibe-phase skill. Build after the FSM is proven so the heuristic feeds a working pipeline.
**Delivers:** Regex + semantic match on "Phase N complete" patterns in Stop hook / transcript; opt-in per session; minimum tool-count guard (>5 tool calls since last phase); "this was wrong" feedback button
**Avoids:** Heuristic false positives (Pitfall 17) — strict end-of-message matching; opt-in default
**Research flag:** False-positive rate needs measurement on real session transcripts before setting defaults

### Phase 8: AST-Aware Context Pruning
**Rationale:** High complexity, independent of the compact FSM. A working compact ritual without AST pruning is already the core differentiator. AST pruning raises the ceiling.
**Delivers:** tree-sitter skeletonization for top 6 languages (TS/JS/Python/Rust/Go/Markdown); re-expansion cache keyed by content hash; HUD badge showing compression
**Avoids:** Grammar version drift (Pitfall 6) — use tree-sitter-language-pack; parse failures treated as passthrough, never data loss
**Research flag:** Measure compression ratios on real sessions before committing to 30-50% claim. Aider repomap is well-documented prior art.

### Phase 9: Distribution + Release Automation
**Rationale:** Final phase. All functionality proven on developer machines.
**Delivers:** GitHub Actions matrix (macOS arm64/x86_64 notarized, Linux x86_64, Windows x86_64 signed); Homebrew tap with prebuilt tarballs + auto-formula-bump; `cargo install vibe-copilot-daemon` (documented 8-10 min build); vibe-phase CC skill markdown
**Avoids:** macOS notarization with sidecar (Pitfall 5) — daemon installed separately; cargo install slow (Pitfall 14) — Homebrew primary; Homebrew bottles (Pitfall 15) — prebuilt tarballs
**Research flag:** Windows EV code-signing (SmartScreen) and Linux distribution format not deeply researched. Spike at phase start. Start Apple Developer Program enrollment in Phase 5 — processing takes days.

### Phase Ordering Rationale

- Phases 1-3 are strictly sequential: IPC transport → actor model → data. Each phase's output is the next phase's input.
- Phase 4 (Tauri shell) requires Phase 3 data to have anything meaningful to display.
- Phase 5 (all panels + alerts) deliberately precedes Phase 6 (compact FSM): a working metrics HUD is independently useful, shippable as alpha, and provides a verified test harness for the FSM.
- Phase 6 is the highest-risk phase; do not compress it or move it earlier.
- Phases 7 and 8 are largely independent and can be reordered based on user feedback from alpha.
- Phase 9 is last but Apple Developer enrollment should start during Phase 5.

### Research Flags

Phases needing deeper research before implementation:
- **Phase 6 (Compact FSM):** Live test required — does `additionalContext` injection cause Claude to execute `/compact` or render it as text? Answer determines entire FSM design.
- **Phase 5 (Overlay mode):** Wayland click-through behavior and Linux GNOME tray support need empirical testing.
- **Phase 9 (Windows):** EV code-signing and SmartScreen reputation path not well-researched.

Phases with standard patterns (skip research phase):
- **Phases 1, 4:** interprocess + hook wrapper; Tauri menubar template — both fully documented
- **Phase 2:** rmcp docs are clear; verify version at start, then proceed
- **Phase 3:** notify + offset-table pattern used by cargo-watch, Deno, rust-analyzer

---

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | All major crates verified on docs.rs; versions confirmed; alternatives explicitly evaluated |
| Features | HIGH | Strong prior art; CC official docs confirm hook/statusline schemas; table stakes derived from observed user behavior |
| Architecture | MEDIUM-HIGH | Hook system and Tauri sidecar verified against official docs; JSONL schema community-documented not officially specified; single-UDS recommendation is first-principles not prior art |
| Pitfalls | MEDIUM-HIGH | Most backed by primary GitHub issues and official docs; Windows distribution and Linux packaging not deeply researched |

**Overall confidence:** MEDIUM-HIGH

### Gaps to Address

- **CC JSONL schema:** No official Anthropic schema doc. Verify by parsing real sessions; build schema validator at parse boundary.
- **`additionalContext` + slash command execution:** Whether Claude executes or renders injected `/compact` is undocumented. Needs live test in Phase 6 spike.
- **Wayland click-through reliability:** Compositor behavior varies (GNOME, KDE, Hyprland). Accept that overlay may degrade to sidebar on some Linux desktops.
- **Windows EV code-signing:** SmartScreen reputation requires EV certificate; cost and timeline not researched.
- **`rmcp` 1.x API stability:** Re-verify Phase 2 API surface at phase start; do not rely on pre-1.x examples.
- **Rate-limit stdin JSON reliability:** Verify `rate_limits` field is consistently present across CC versions before building rate-limit display on it.

---

## Sources

### Primary (HIGH confidence)
- [Claude Code Hooks Reference](https://code.claude.com/docs/en/hooks) — hook event names, schemas, additionalContext injection
- [Claude Code Monitoring Docs](https://code.claude.com/docs/en/monitoring-usage) — OTel metrics/events schema
- [Claude Code Statusline Docs](https://code.claude.com/docs/en/statusline) — stdin JSON fields
- [rmcp / modelcontextprotocol/rust-sdk](https://github.com/modelcontextprotocol/rust-sdk) — official Rust MCP SDK
- [Tauri v2 official docs](https://v2.tauri.app) — sidecar, IPC, tray, window customization, signing
- [interprocess crate](https://docs.rs/interprocess) — cross-platform local sockets
- [notify crate](https://crates.io/crates/notify) — cross-platform FS events
- [tree-sitter](https://github.com/tree-sitter/tree-sitter) — parser runtime
- [Aider repomap](https://aider.chat/2023/10/22/repomap.html) — tree-sitter tag extraction prior art
- [matklad — Large Rust Workspaces](https://matklad.github.io/2021/08/22/large-rust-workspaces.html) — workspace layout
- Primary GitHub issues: tauri#13415, tauri#11992, anthropics/claude-code#6305, #4809, #46601, #13572, #21351, rust#56533, tree-sitter#3095

### Secondary (MEDIUM confidence)
- [Claude HUD GitHub (9K stars)](https://github.com/jarrodwatts/claude-hud) — competing UX patterns
- [ccusage GitHub](https://github.com/ryoppippi/ccusage) — telemetry conventions
- [Claude Code Usage Monitor](https://github.com/Maciek-roboblog/Claude-Code-Usage-Monitor) — burn-rate chart patterns
- [MindStudio — /compact guide](https://www.mindstudio.ai/blog/claude-code-compact-command-context-management) — 60% compact threshold
- [Smashing Magazine — Designing for Agentic AI](https://www.smashingmagazine.com/2026/02/designing-agentic-ai-practical-ux-patterns/) — autonomy/trust UX
- [tauri-macos-menubar-app-example](https://github.com/ahkohd/tauri-macos-menubar-app-example) — verified menubar pattern
- [tree-sitter-language-pack](https://github.com/kreuzberg-dev/tree-sitter-language-pack) — grammar consolidation
- [Swarmia — reduce interruptions](https://www.swarmia.com/blog/reduce-interruptions-help-engineers-stay-in-flow/) — 20-23 min flow re-entry cost

### Tertiary (LOW confidence — needs validation)
- [CC JSONL transcript schema](https://fazm.ai/blog/claude-code-previous-sessions-jsonl-transcripts) — community-documented; verify against live sessions
- [Tauri overlay cursor-polling pattern](https://blog.manasight.gg/why-i-chose-tauri-v2-for-a-desktop-overlay/) — needs empirical Wayland testing

---
*Research completed: 2026-04-19*
*Ready for roadmap: yes*
