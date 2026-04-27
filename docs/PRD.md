# PRD: Vibe Copilot — a live HUD + orchestrator for Claude Code

**Status:** draft v1 · **Owner:** hankssha@gmail.com · **Date:** 2026-04-19

---

## 1. Context

Claude Code power users burn through 5-hour session budgets and weekly rate-limit ceilings without realizing it until the session stalls or a run gets compacted mid-tool-call. There is no always-on visibility into session usage, context window consumption, agent/skill activity, or rate of burn. When context does fill up, `/compact` is a blunt instrument — it snapshots whatever state the conversation happens to be in, not a clean phase boundary.

Vibe Copilot is an open-source companion app that gives Claude Code users a live dashboard of what their session is doing, nudges them before they hit trouble, and orchestrates compaction at clean phase boundaries so autonomous long-running sessions don't lose important state.

The outcome we want: a CC power user glances at the HUD, sees "72% session / 38% context / phase 2 of 4 in progress / MCP tool X running," and trusts the tool to auto-compact cleanly at the next phase boundary without blowing up mid-implementation.

---

## 2. Target user & core job

**Primary users:** all three CC power-user segments, with opinionated defaults:
1. Max-plan users hitting 5-hour + weekly limits
2. API-mode users who care about $ cost
3. Agent/skill builders who want deep telemetry

**Core jobs:**
- See session state without breaking flow (no `/status`, no pausing)
- Know before a rate limit ends the session
- Trust the agent to manage its own context across long plans
- Learn from past sessions (which tools/skills burned context)

---

## 3. Features (v1 scope)

### F1: Live HUD with real-time visualization
Single window, three user-switchable display modes:
- **Menubar icon** (default, minimal): tiny usage % and alert dot in the system menubar, click to expand full dashboard
- **Dockable sidebar**: snaps to screen edge, persistent panel next to terminal/editor
- **Transparent HUD overlay**: semi-transparent, click-through when idle, opaque on alert (game-HUD aesthetic)

Panels shown in real time:
- Session usage (5-hour budget): % + bar + time-to-reset
- Weekly rate-limit ceiling: % + bar
- $ cost (API mode only): running total + per-hour burn rate
- Tokens/minute throughput: sparkline
- Context window: % filled + current turn count
- Active skill/agent: name, elapsed time, nested depth if sub-agent
- Current MCP tool in flight (if any)
- Current phase (if a plan is active): "phase 2 of 4 — implementing auth middleware"

### F2: Alert system (80%, 90%, 50%)
Triggers:
- Session usage reaches 80% (warn) and 90% (critical)
- Weekly rate-limit 80%/90%
- API $ cost crossing user-configured thresholds
- Context window reaches 50%

Channels (multi-select, both default on):
- **In-window flashing + color shift**: HUD panel turns amber at 80% / red at 90%, pulses
- **Configurable sound alert**: chime at 80%, sharper at 90%, user-selectable sound file, mutable per-session

Explicitly not in v1: OS native notifications, text-to-speech.

### F3: Phase-aware autonomous compaction
This is the load-bearing feature. Fully autonomous — no per-event user prompt. The tool partitions an implementation plan into phases and runs a structured compact ritual at phase boundaries.

**Pre-compact ritual** (runs at phase boundary OR when context hits 50%, whichever first):
1. Tool injects into CC: `"I'm about to compact. Enter plan mode and summarize our exact progress and the next 3 specific steps."`
2. Wait for Claude to produce the summary in plan mode.
3. Capture: current feature, architectural decisions, constraints, active bug state, file paths in flight, next 3 steps.
4. Run templated compact:
   ```
   /compact Task: [Current Feature].
   Preserve: [Architectural Decision], [Specific Constraints], [Active Bug State].
   Preserve the implementation plan we just generated and the specific file paths we are modifying.
   ```

**Phase detection:** primary signal is an MCP tool call from Claude (`phase_complete(phase_id, summary)`), wrapped in a lightweight skill so Claude is prompted to call it. Fallback heuristic: plan-mode output matching `"Phase N complete"` pattern.

### F4: Context management — AST-aware pruning
The tool uses AST-aware pruning on the file-read context:
- Parse code files that have been read into context
- Keep AST nodes touched by the current phase (functions/classes being modified, their immediate callers/callees)
- Collapse untouched siblings into signatures-only summaries
- Re-expand on demand if Claude re-references a collapsed node

Expected compression: 30–50% on prose-heavy sessions, without breaking code semantics.

---

## 4. Architecture: MCP + hooks hybrid

Single Rust binary, two modes:

```
+---------------------------+
|   Claude Code session     |
|   (one per terminal)       |
+----+-------+---------------+
     |       |
     | hooks | MCP tool calls
     v       v
+---------------------------+       +----------------+
|  vibe-copilot daemon      |<----->|  Tauri HUD     |
|  (Rust, long-running)     |  IPC  |  (webview UI)  |
|                           |       +----------------+
|  - hook receiver (socket) |
|  - MCP stdio server       |
|  - JSONL tailer           |
|  - metrics aggregator     |
|  - AST pruner             |
|  - compact orchestrator   |
+---------------------------+
```

**Hooks consumed** (passive observation):
- `SessionStart` — bind daemon to new session, create per-session socket
- `UserPromptSubmit` — count turn, measure prompt tokens
- `PreToolUse` / `PostToolUse` — track tool activity, MCP tool in flight, token cost per call
- `PreCompact` — last-chance hook to enrich compact payload with preservation template

**MCP tools exposed** (active signaling from Claude):
- `phase_start(phase_id, description, expected_steps)` — Claude announces start of a phase
- `phase_complete(phase_id, summary, next_steps)` — Claude signals phase boundary; daemon triggers compact ritual
- `request_compact(reason)` — Claude can proactively request compaction
- `session_state()` — read-only, returns current metrics so Claude can self-check

**Per-session binding:** daemon opens `~/.vibe-copilot/sessions/<session_id>.sock` per session. HUD discovers sessions by scanning that directory.

**Multi-session in v1:** per-session pop-ups only. Each CC session spawns its own HUD process. Aggregate view deferred to v2.

---

## 5. Data sources & metrics

| Metric | Source |
|---|---|
| Session usage % (5-hr) | CC `/status` JSON output, polled every 30s; cross-check via UserPromptSubmit token counts |
| Weekly rate-limit % | CC `/status` JSON output |
| Context window % | JSONL tail — sum of turn tokens vs. model max |
| $ cost (API mode) | Token count × published pricing; user sets API mode in config |
| Tokens/min | Rolling 60s window from hook events |
| Active skill/agent | Hook `PreToolUse` payload inspection |
| MCP tool in flight | Hook `PreToolUse` / `PostToolUse` delta |
| Current phase | MCP `phase_start` / `phase_complete` calls |

---

## 6. Phase-aware compact protocol (detail)

Triggers (first to fire wins):
1. `phase_complete` MCP call from Claude
2. Context window crosses 50%
3. Session usage crosses 90% (emergency — preserve and checkpoint)

Ritual (runs autonomously, no user prompt):
1. Daemon injects into the session via a hook-triggered prompt: `"I'm about to compact. Enter plan mode and summarize our exact progress and the next 3 specific steps."`
2. Wait up to 90s for Claude's plan-mode response.
3. Parse response → extract (feature, decisions, constraints, bug-state, files, next-steps).
4. Issue `/compact` with the template from §3.F3 step 4.
5. Log the compact event (session id, timestamp, preserved fields) to `~/.vibe-copilot/history/<session_id>/compacts.jsonl` for replay.

Failure modes handled:
- Claude doesn't respond within 90s → fallback compact with generic template, log a warning in HUD
- Compact itself fails → HUD shows red state, user notified via in-window flash + sound
- Injection prompt arrives mid-tool-call → queue until PostToolUse fires

---

## 7. 10x vision (post-v1)

Two features that make this magical, not just useful:
- **Predictive compaction** (v2): learn per-user burn patterns from `compacts.jsonl` + session history. HUD shows "at this burn rate you'll hit 90% in 12 minutes — pre-emptive compact now?" Trained locally, no data leaves the machine.
- **Cross-session memory graph** (v2): graph of files/skills/MCP tools touched across all past sessions. Click a node to resume that thread in a new CC session. Lives in the sidebar mode as a second tab.

Architecture constraint: session-history JSONL + compact logs must be retained (not auto-deleted) and structured so a later graph builder can consume them.

---

## 8. Distribution

- GitHub Releases with signed binaries for macOS (arm64 + x86_64), Linux (x86_64), Windows (x86_64)
- Homebrew tap: `brew install vibe-copilot/tap/vibe-copilot`
- `cargo install vibe-copilot` for Rust users
- MCP server registered so users add one line to `~/.claude/settings.json`
- Full source MIT-licensed, contributor-friendly

Explicitly not in v1: CC plugin registry entry. Revisit once plugin API stabilizes.

---

## 9. Out of scope (v1)

- OS-native notifications (in-window flash + sound only)
- Text-to-speech alerts
- Aggregate multi-session dashboard (v2)
- Predictive compaction (v2)
- Cross-session memory graph (v2)
- Mandarin/translation-based compression (dropped — see Appendix A)
- CC plugin registry packaging (revisit after plugin API stabilizes)
- Mobile companion app
- Team/cloud sync

---

## 10. Engineering layout

```
vibe-copilot/
├── crates/
│   ├── daemon/          # long-running Rust daemon
│   │   ├── src/hooks/         # hook receiver (HTTP/UDS)
│   │   ├── src/mcp/           # MCP stdio server
│   │   ├── src/jsonl/         # JSONL tailer
│   │   ├── src/metrics/       # aggregator + ring buffers
│   │   ├── src/compact/       # phase-aware compact orchestrator
│   │   └── src/ast_prune/     # AST-aware pruning
│   └── hud/             # Tauri app (Rust backend + web UI)
│       └── ui/                # React or Svelte
├── skills/
│   └── vibe-phase/      # CC skill that teaches Claude to call phase_start/complete
└── docs/
```

Prior art to study before writing:
- aider's repomap (AST ranking): https://github.com/paul-gauthier/aider
- MCP Rust server reference: `rmcp` crate
- Tauri v2 starter for menubar apps

---

## 11. Verification — how to test end-to-end

**Setup:**
```bash
cargo build --release
./target/release/vibe-copilot daemon &
./target/release/vibe-copilot hud &
# add MCP entry to ~/.claude/settings.json
```

**Golden path test:**
1. Start a fresh CC session in a test repo.
2. Confirm menubar icon appears with 0% session, 0% context.
3. Run a moderately long task (~20 turns).
4. Verify HUD updates in real time: session %, context %, tool calls.
5. Artificially inflate context (read a huge file) to cross 50%.
6. Observe: pre-compact ritual fires → Claude enters plan mode → summarizes → compact runs → context drops.
7. Inspect `~/.vibe-copilot/history/<session_id>/compacts.jsonl` — preserved fields must match the template.

**Alert test:**
1. Mock the 5-hour budget tracker to report 80% → in-window flash + sound fires.
2. Push to 90% → red state + sharper sound.
3. Mute alert for session → confirm silence on subsequent crossings.

**Phase boundary test:**
1. Install the `vibe-phase` skill.
2. Ask Claude to implement a 3-phase feature.
3. At phase 1 complete, Claude calls `phase_complete` MCP tool → daemon triggers ritual → compact runs → Claude starts phase 2 with clean context.

**Failure modes:**
- Kill daemon mid-session: HUD shows disconnected, CC continues normally.
- Daemon can't reach MCP: fallback to hooks-only mode, log warning.
- Compact fails: red banner, user prompted to `/compact` manually.

---

## 12. Rollout phases

**v1 (4–6 weeks):**
- F1 visualization (all three display modes)
- F2 alerts (in-window + sound)
- F3 phase-aware compact (MCP + hooks, full ritual)
- F4 AST pruning
- Per-session HUD
- Distribution via GitHub Releases + Homebrew + cargo

**v2 (2–3 months after v1):**
- Aggregate multi-session dashboard
- Predictive compaction
- OS-native notifications

**v3 (6 months after v1):**
- Cross-session memory graph
- CC plugin registry packaging

---

## Open questions

- Visual design: three window modes described but no wireframes. Recommend a dedicated design pass after v1 architecture ships.
- Exact $ cost calibration across model variants — needs a pricing config file kept up to date.
- Session identification: daemon matches CC process to JSONL via PID + parent-terminal-tty pair; fall back to most-recent-modified JSONL.
- The `vibe-phase` skill prompt design (teaching Claude when to call `phase_start`/`phase_complete`) is a mini-PRD of its own.

---

## Appendix A: Why Mandarin compression was dropped

Original idea: translate user prompts + Claude's internal reasoning to Mandarin before sending, on the theory that Mandarin characters are information-dense.

Problem: Claude uses a BPE tokenizer trained heavily on English. Common English words like "function" or "refactor" are often 1–2 tokens. Mandarin characters frequently tokenize to 1–3 tokens each because CJK is underrepresented in the BPE vocabulary. Translating English prose to Mandarin in Claude typically **inflates** token count.

Decision: drop Mandarin for v1. AST-aware pruning is the real win. Revisit only after an empirical benchmark confirms savings.

---

## Appendix B: Architecture alternatives considered

1. **Hooks-only daemon** — simpler (~2-3 weeks), but phase detection via heuristic parsing is unreliable. Rejected.
2. **CC plugin + sidecar** — best UX, but couples to CC plugin API (still maturing). Rejected.
3. **Pure JSONL observer** — safest, zero integration risk, passive-only. Can't trigger compact. Rejected.

**Chosen:** MCP + hooks hybrid (§4) — the only approach that enables Claude to actively signal phase boundaries.
