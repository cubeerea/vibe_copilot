# Feature Landscape: Vibe Copilot

**Domain:** Claude Code companion HUD + autonomous compaction orchestrator
**Researched:** 2026-04-19
**Overall confidence:** HIGH (strong prior art; established CC ecosystem conventions)

## Overview

The CC companion HUD space crystallized in Q1 2026. Three categories of prior art exist:

1. **Terminal statuslines** (ccstatusline, ClaudeCodeStatusLine, rz1989s, Claude HUD — 9K stars): live, in-terminal, single-line, hook/stdin-driven
2. **CLI analyzers** (ccusage, Claude-Code-Usage-Monitor): on-demand reports from JSONL logs, some with live dashboards
3. **Cross-agent dashboards** (Claude HUD Dashboard by Marc Nuri, BurnRate.app): multi-device status aggregation

**Gap Vibe Copilot fills:** None of these are always-on native desktop HUDs with autonomous compaction orchestration. Statuslines are terminal-bound and static. CLI tools require invocation. No one does phase-aware autonomous `/compact`. This is the defensible wedge.

**Design tension to resolve throughout:** Every feature must pass the "flow-state test" — a developer in a 2-hour agent run should *never* be pulled out of flow by the HUD. Cost of interruption = 20-23 min re-entry (Swarmia, Graphite research). This biases heavily toward glanceable, ambient, low-contrast UI and sparing alerts.

---

## Table Stakes

Missing any of these and CC power users will use Claude HUD or ccstatusline instead. These are what the market now expects from a session monitor.

### Session & Usage Telemetry

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| **Context window % with color bar** | Established convention across Claude HUD, ccstatusline, /context. Green/yellow/red thresholds (e.g. 70%/85%) are now standard visual language. Users literally map mental state to these colors. | Low | Use 60%/80%/90% thresholds — research says compact *before* 80% to preserve Claude's judgment of what matters. Default bar needs exact token count on hover. |
| **Session rate-limit usage (5-hour window)** | #1 pain point for Max-plan users per rate-limit research: "no way to make informed decisions about when to start a new feature" without visibility. ccusage, BurnRate, Claude HUD all expose this. | Low | Pull from `rate_limits` object in statusline stdin JSON when available (Claude HUD pattern). Fall back to session JSONL parsing. |
| **Weekly rate-limit usage** | Max-plan users hit weekly caps hardest. Recent GitHub issue #41788 and MacRumors coverage (March 2026) show this as *the* current hot pain. | Low | Display alongside session; different reset cadence means users need both at a glance. |
| **Token burn rate (tokens/min)** | ccburn, Claude-Code-Usage-Monitor, BurnRate.app all lead with this. Power users use burn rate to predict "will this session finish before limit?" | Medium | Sparkline over last 10-15 min is the established pattern (ccburn uses Plotext line chart). Single number is insufficient — trend matters. |
| **Cost display (API mode)** | ccusage, rz1989s statusline, Cursor panels all surface $ for API users. Max-plan users care less but still want it. | Low | Toggle based on auth mode (subscription vs. API key). Use `cost_usd` from API request events / OTel metric `claude_code.cost.usage`. |
| **Current model indicator** | Every statusline shows this. Users switch between Sonnet/Opus/Haiku in a session and need reminder of current cost profile. | Low | Small text label. Changes when model switches. |

### Session State Visibility

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| **Active tool call in flight** | Claude HUD's killer feature: "✓ Read ×3 ⟳ Grep". Users want to know "is it stuck or thinking?" during long runs. | Medium | Hook into PreToolUse/PostToolUse. Show spinner during execution, completion aggregate after. |
| **Active agent / subagent indicator** | Claude HUD shows "explore [haiku]: Finding auth code (2m 15s)". Critical for agent/skill builders — target segment #3. | Medium | Parse transcript JSONL or use skill_activated event. Show name + elapsed. |
| **Current MCP server activity** | Users run many MCP servers; knowing which is busy helps debug hangs. | Medium | Hook-based; filter tool calls by mcp_server_name attribute. |
| **Current phase indicator** | Unique differentiator hook, but once users adopt phase-awareness it becomes expected. Shows "Phase 3/5: Implementation" | Low | Driven by MCP `phase_start/complete` calls. Display as text badge. |
| **Todo / task progress** | Claude HUD shows "Fix auth bug (2/5)". Users parse TODO state from transcript. | Medium | Parse TodoWrite tool outputs from transcript JSONL. |

### Alerts

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| **Configurable usage thresholds** | Every monitor has these (80%/90% defaults). Power users will customize. | Low | 80% session, 90% session, 80% weekly, 90% weekly, 50% context defaults per PROJECT.md. |
| **In-window visual flash** | PROJECT.md v1 spec. Non-disruptive since user must be looking at HUD anyway. | Low | Brief color pulse / border flash. No OS notifications in v1 per spec. |
| **Configurable alert sound** | User-customizable sounds are standard in menubar apps. Allows silent mode for focus blocks. | Low | Bundle 3-5 defaults; allow custom file. Support "no sound" for DND. |
| **Snooze / acknowledge** | One-time alerts become ignored. Dismissable alerts become noise. Must have snooze to avoid alert fatigue. | Low | Dismiss for N minutes or until reset. |

### Display Modes

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| **Menubar icon (default)** | macOS menubar apps are the ambient-info standard (from Menubar.app research). Users expect menubar-first for always-on tools. | Medium | Tauri v2 supports natively. Icon shows at-a-glance status (color + optional % label). Click opens popover. |
| **Dockable sidebar** | For users who want more info permanently visible than menubar allows. Windsurf/Cursor-style. | High | Dockable/detachable window. Remembers position per display. |
| **Transparent overlay** | Power-user differentiator — hudkit-style always-on-top. Appeals to streamers/screencasters/tiling-WM users. | High | Tauri supports `alwaysOnTop` + `decorations: false` + opacity. Click-through toggle is critical (otherwise it blocks work). |
| **Mode switching** | Users switch based on context (pairing vs. solo vs. focus). | Medium | Single keyboard shortcut or menubar action. Preserves state. |

### Compaction Basics

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| **Manual compact trigger** | `/compact` is a CC primitive. Users expect a one-click equivalent. | Low | HUD button → sends to MCP `request_compact`. |
| **Compact event log** | ccusage logs help debug "why did I compact there?". Users need audit trail. | Low | Per PROJECT.md: `~/.vibe-copilot/history/<session_id>/compacts.jsonl`. |
| **Pre-compact summary prompt injection** | Well-documented CC community best practice: inject plan-mode summary before `/compact`. Users expect this to be automated. | Medium | Per PROJECT.md spec: inject prompt → wait 90s → extract → run templated `/compact`. |

---

## Differentiators

What sets Vibe Copilot apart. None of the prior art has these. These are the reasons a user picks Vibe Copilot over Claude HUD.

### Phase-Aware Autonomous Compaction (THE wedge)

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| **Autonomous compaction at phase boundaries** | No one else does this. Claude's auto-compact at context fill "often gets it wrong, discarding architectural decisions" (MindStudio research). Manual `/compact` requires user vigilance. This is the "trust the tool" promise. | High | Requires MCP phase_complete signal + fallback heuristic. Triggers pre-compact ritual. |
| **Templated `/compact` with preservation directives** | Users discovered custom `/compact Focus on X` works better — but no one automates it. Vibe injects `Preserve: [Decisions], [Constraints], [Bug State]` template. | Medium | Template configurable; include file-paths and implementation plan per PROJECT.md. |
| **Phase-complete ritual UI** | The "ritual" is the moment of trust. User needs to *see* and *feel* compaction happening gracefully. Like Time Machine's reassuring backup animation. | Medium | Show: "Phase 3 complete → capturing summary → compacting (12s)". Visual countdown. Cancel button for first 5 seconds. |
| **Pre-compact state extraction** | Before `/compact`, capture decisions/constraints/bug-state. Differentiator over CC's built-in compaction. | Medium | Inject plan-mode prompt, wait 90s, parse response, feed into `/compact` template. |
| **AST-aware context pruning** | 30-50% compression on code-heavy sessions per PROJECT.md. No competitor does this. Aider repomap is the closest prior art. | High | Rust AST parsing per-language; keep declarations/imports, drop bodies until needed. Flag: "Pruned 12 files (saved 18k tokens)". |
| **Phase detection fallback heuristic** | When MCP `phase_complete` isn't called, detect "Phase N complete" patterns in transcripts. Works even without vibe-phase skill. | Medium | Regex + semantic match on recent assistant messages. Medium confidence — show prompt before auto-compacting. |

### Agent / Skill Deep Telemetry (segment #3 target users)

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| **Tool call heatmap / frequency** | Agent/skill builders want to see "which tools is my agent overusing?" — no existing tool shows this live. | Medium | Grouped bar chart in popover. Aggregate by tool_name over session. |
| **Per-subagent token accounting** | "This `explore` agent burned 15k tokens — too expensive." Currently users guess. | Medium | Track tokens per agent_context boundary in transcript. |
| **Skill invocation timeline** | Timeline of skill_activated events. Helps builders debug "why did my skill fire here?" | Medium | Horizontal timeline in popover. Click to see context. |
| **MCP server health indicator** | Users run 5-10 MCP servers. Knowing which is slow / failing is actionable. | Low | Aggregate tool_result duration_ms per mcp_server. Flag slow ones. |

### Burn-Rate Intelligence

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| **Time-to-limit projection** | "At current rate, you'll hit 80% in 47 min" — beats every competitor's static % display. Maciek-roboblog monitor does this as ML prediction; a linear extrapolation version is table stakes for v1. | Medium | Simple moving-average of token rate × remaining budget. v2: ML model (see PROJECT.md 10x features). |
| **Burn-rate sparkline in menubar** | Tiny inline chart in menubar icon itself (not just popover). Mirrors iStat Menus CPU graphs. | Medium | 15-minute sparkline rendered into menubar icon bitmap. |
| **"Should I compact now?" nudge** | Soft recommendation when context is 60-70% AND burn rate is high AND no phase boundary is near. User decides. Never auto-interrupts. | Medium | Heuristic scoring; surface only in popover, not as alert. |

### Session History & Retrospection

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| **Compact replay viewer** | Click a past compact → see what was preserved / dropped. Builds trust in autonomous compaction. | Medium | Read `compacts.jsonl`; render as diff view. |
| **Per-session retrospective** | End-of-session: "This session burned 340k tokens across 4 phases. Compact events: 2. Worst offender: Grep (42k)." | Medium | Summary card shown on session end. |
| **Structured JSONL retention for v2 graph** | Per PROJECT.md: "retained and structured for future graph builder". Design schema now to avoid v2 migration. | Low | Define schema upfront: session_id, phase_id, event_type, tokens, timestamp. |

### Design Polish

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| **Adaptive menubar icon (light/dark)** | Menubar app research: "many apps get this wrong". Getting it right = instant credibility. | Low | Template image / vector rendering. Auto-adapts to macOS menubar theme. |
| **Zero-config first-run** | CC hooks install automatically on install. Detect CC, offer to install hooks + skill. Competitors require manual config. | Medium | Post-install script. User sees HUD within 60s of install. |
| **Per-project config** | Agent builders work across many projects with different phase structures. Per-project thresholds + templates. | Low | `.vibe-copilot/config.toml` in project root overrides global. |

---

## Anti-Features

Things that look useful but hurt UX or distract from the core wedge. Explicitly do NOT build these.

| Anti-Feature | Why Avoid | What to Do Instead |
|--------------|-----------|-------------------|
| **Full conversation transcript viewer** | CC's own `/resume` and native terminal already show this better. Building it here creates scope creep into "CC rewrite" territory. | Link out to transcript JSONL file path. Let OS handle opening. |
| **Prompt editing / re-running from HUD** | Duplicates CC's `/rewind`. Adds huge surface area. Users will never trust a second-class prompt editor. | None. Send users to native CC for this. |
| **OS-native toast notifications (v1)** | Notifications pull users out of flow — 20-23 min re-entry cost. In-window flash + sound is enough for v1. PROJECT.md correctly defers to v2. | Keep alerts in-HUD only. Consider OS notifications for v2 but only for terminal states (limit hit, compact failed). |
| **Text-to-speech alerts (v1)** | Extreme interruption. Users with headphones are already focused. PROJECT.md correctly defers. | Configurable sound only in v1. |
| **Full-window "dashboard app" mode** | Menubar app research: "respect menubar as space for status indicators rather than full-blown dashboards". Building a 4th "big dashboard" mode dilutes the glance-ability promise. | Three modes per PROJECT.md (menubar / sidebar / overlay) is enough. Popover expansion on click covers power-user depth. |
| **Aggregated multi-session view (v1)** | PROJECT.md correctly defers. Adds architectural complexity (aggregator daemon, cross-session state) that obscures the single-session core loop. | Per-session HUD v1 only. |
| **Team / cloud sync** | PROJECT.md: "not planned". Local-first is a feature. Users running autonomous agents in personal sessions don't want team leakage. | Explicitly document as never-planned. Single-user local app. |
| **Gamification / streaks / productivity scoring** | Cursor/GitHub-style "you coded X days in a row" is flow-disrupting and misaligned with agent-centric work. Power users react badly to gamification in pro tools. | Neutral metrics only. No streaks, badges, leaderboards. |
| **Suggestions / prompt coaching** | "You could save tokens by rephrasing" — condescending and slow. CC users are advanced. | None. Users know their craft. |
| **Predictive auto-compact (v1)** | PROJECT.md correctly defers to v2. ML model adds deploy complexity (model file, inference runtime). v1 deterministic phase-based compaction is more trustworthy anyway. | Deterministic phase boundaries + user override in v1. |
| **Configurable widgets / plugin API** | Adding a plugin system in v1 means supporting a plugin API forever. ccstatusline did this and now carries the compatibility burden. | Opinionated built-in panels. Revisit plugin API in v2 after patterns stabilize. |
| **Inline chat / AI commentary** | "HUD with a Claude chatbot" creates context-window recursion (HUD burns tokens *about* token usage). Defeats the purpose. | Passive observation only. |
| **Cross-agent support (Cursor, Codex, Windsurf) in v1** | BurnRate.app chose this and diluted focus. Doing CC well is the moat. Multi-agent is a v3 consideration. | CC-only v1. Revisit after CC market position is secure. |
| **CC plugin registry packaging** | PROJECT.md correctly defers. CC plugin API is unstable (flagged in architecture decisions). Binding to it prematurely risks rewrite. | GitHub Releases + Homebrew + cargo install per PROJECT.md. |

---

## Feature Dependencies

### Data-flow dependencies

```
Hook receiver (SessionStart, PreToolUse, PostToolUse, UserPromptSubmit, PreCompact)
    ├→ Active tool indicator
    ├→ Tool call heatmap
    ├→ Session history (compacts.jsonl)
    └→ Context window % (derived from usage events)

MCP server (phase_start, phase_complete, request_compact, session_state)
    ├→ Phase indicator
    ├→ Autonomous compaction trigger
    └→ Per-phase token accounting

Statusline stdin JSON (if CC provides it)
    ├→ Rate limit % (subscriber rate_limits data)
    ├→ Precise token counts
    └→ Model indicator

Transcript JSONL parsing
    ├→ Agent / subagent status
    ├→ Todo progress
    ├→ Skill invocation timeline
    └→ Fallback heuristic for phase detection
```

### Feature-level dependencies

```
Core telemetry (tokens, context, rate limits)  [must be first]
    └→ Sparklines & burn rate  [needs time-series data]
        └→ Time-to-limit projection  [needs burn rate history]

Phase detection (MCP primary + heuristic fallback)  [must be before ritual]
    └→ Pre-compact ritual UI  [needs reliable phase signal]
        └→ Autonomous compaction  [needs ritual to exist first]
            └→ Compact event log  [records ritual outcome]
                └→ Compact replay viewer  [reads log]

Menubar mode  [must be first display mode]
    └→ Sidebar mode  [can reuse popover UI components]
    └→ Overlay mode  [reuses renderer, adds click-through + transparency]

Hook receiver + MCP server  [foundation]
    └→ Everything else
```

### Build order implied by dependencies

1. **Foundation:** daemon, socket binding, hook receiver, MCP server
2. **Core telemetry:** context %, rate limits, cost, tokens/min
3. **Basic HUD (menubar):** color bar, numbers, tool-in-flight
4. **Alerts:** thresholds, flash, sound
5. **Phase detection:** MCP primary, heuristic fallback
6. **Compaction pipeline:** ritual UI, template injection, autonomous trigger, event log
7. **Additional display modes:** sidebar, overlay
8. **Power features:** burn-rate intelligence, agent telemetry, AST pruning
9. **Polish & history:** replay viewer, retrospective, adaptive icons

---

## MVP Recommendation

If the roadmap must compress, the minimum-credible-release is:

**MVP ("it works"):**
1. Menubar mode with context % + session rate-limit % + tokens/min (single sparkline)
2. In-window flash alerts at 80%/90% thresholds
3. MCP-driven phase detection + manual one-click compact trigger (no autonomous yet)
4. Compact event log (`compacts.jsonl`)
5. Zero-config install flow (auto-register hooks + skill)

**V1 ("the promise delivered"):**
6. Autonomous compaction at phase boundaries (the wedge)
7. Pre-compact ritual UI with cancel window
8. Fallback phase-detection heuristic
9. Templated `/compact` with preservation directives
10. Weekly rate-limit display
11. Sidebar + overlay modes

**Defer to v1.1+:**
- AST-aware pruning (high complexity; do it well or don't ship it)
- Agent/skill deep telemetry (segment #3 users will tolerate waiting)
- Time-to-limit projection (nice-to-have; burn-rate sparkline is the must-have)
- Session retrospective (adjacent to core loop)

**Defer to v2 (per PROJECT.md):**
- Predictive compaction (ML model)
- Cross-session memory graph
- Multi-session aggregate dashboard
- OS-native notifications
- TTS alerts

---

## Design Principles to Encode in Roadmap

1. **Glance test:** every panel must be readable in <500ms peripheral glance. If it needs focus to parse, redesign.
2. **Flow-state protection:** alerts are adversarial interruptions. Default to "less." Users will opt *in* to more, not opt out.
3. **Trust through transparency:** autonomous compaction is scary. Always show what's happening, always provide a cancel window, always log for retrospection. (Source: agentic AI UX research — "micro-inflection points build trust".)
4. **Menubar-first, not dashboard-first:** resist the gravitational pull toward "more is more." The constraint is the feature.
5. **CC-native, not CC-replacement:** every feature must make CC better, never duplicate what CC does natively.
6. **Local-first, always:** no cloud sync, no telemetry uploads, no accounts. Session history is the user's.

---

## Open Questions for Requirements Definition

1. **Plan-mode summary format:** what exact prompt do we inject pre-compact? Schema needs definition before the ritual can be built.
2. **Heuristic phase-detection thresholds:** false-positive rate on "Phase N complete" regex needs measurement. What's the cost of a mis-detected phase boundary triggering unwanted compact?
3. **Cancel window duration:** 5 seconds in the spec above is a guess. Test with users. Could be 10-15s.
4. **Rate-limit stdin JSON availability:** Claude HUD says "enabled by default when Claude Code provides subscriber rate_limits data on stdin." Verify this is reliable across CC versions before relying on it.
5. **Burn-rate window size:** 10 min? 15 min? Affects sparkline noise vs. responsiveness. Default choice needs user testing.
6. **AST pruning preview:** show user "we're about to prune these files" before doing it, or do silently? Trust/autonomy tradeoff.

---

## Sources

**Primary (HIGH confidence):**
- [Claude Code Monitoring Docs (official)](https://code.claude.com/docs/en/monitoring-usage) — OTel metrics/events schema
- [Claude Code Statusline Docs (official)](https://code.claude.com/docs/en/statusline) — stdin JSON fields
- [Claude HUD GitHub (9K stars)](https://github.com/jarrodwatts/claude-hud) — closest competing UX
- [ccusage GitHub](https://github.com/ryoppippi/ccusage) — established telemetry conventions
- [Claude Code Usage Monitor (Maciek-roboblog)](https://github.com/Maciek-roboblog/Claude-Code-Usage-Monitor) — ML prediction prior art

**Contextual (MEDIUM confidence):**
- [How to Use /compact (MindStudio)](https://www.mindstudio.ai/blog/claude-code-compact-command-context-management) — 60% threshold best practice
- [GSD Framework for Claude Code (MindStudio)](https://www.mindstudio.ai/blog/gsd-framework-claude-code-clean-context-phases) — phase-boundary ritual prior art
- [Designing for Agentic AI (Smashing Magazine, Feb 2026)](https://www.smashingmagazine.com/2026/02/designing-agentic-ai-practical-ux-patterns/) — autonomy/trust UX patterns
- [Reduce Interruptions (Swarmia)](https://www.swarmia.com/blog/reduce-interruptions-help-engineers-stay-in-flow/) — 20-23 min re-entry cost
- [Claude HUD Review (Emelia)](https://emelia.io/hub/claude-hud-plugin-review) — color-coded threshold conventions
- [ccburn: Visual Token Tracking](https://juanjofuchs.github.io/ai-development/2026/01/13/introducing-ccburn-visual-token-tracking.html) — burn-rate chart patterns
- [Claude Code Rate Limit Drain (MacRumors, March 2026)](https://www.macrumors.com/2026/03/26/claude-code-users-rapid-rate-limit-drain-bug/) — current pain signal

**Supporting (LOWER confidence — WebSearch only):**
- [Why I Build macOS Menu Bar Apps](https://dev.to/heocoi/why-i-build-macos-menu-bar-apps-2eg) — menubar design philosophy
- [Apple HIG: The Menu Bar](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar) — official design guidance
- [Dashboard Design Patterns](https://dashboarddesignpatterns.github.io/patterns.html) — visualization patterns for compact displays
- [AI Observability & Trust (Sendbird)](https://sendbird.com/blog/ai-agent-observability) — trust-through-transparency principle
