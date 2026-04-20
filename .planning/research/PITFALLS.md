# Domain Pitfalls

**Domain:** Rust daemon + Tauri v2 HUD companion for Claude Code (MCP + hooks hybrid architecture)
**Researched:** 2026-04-19
**Overall confidence:** MEDIUM-HIGH (most pitfalls verified against official docs, GitHub issues, and real-world reports; a few extrapolated from adjacent domains)

---

## Critical Pitfalls

These cause rewrites, user-visible breakage, or fundamental architectural regret.

### Pitfall 1: Transparent Tauri Windows Lose Transparency After DMG Bundling on macOS

**What goes wrong:** The transparent HUD overlay works perfectly in `tauri dev`, but after bundling and distributing a `.dmg`, users see a solid white (or black) window instead. Also: transparent windows show incorrect borders on macOS (missing inner light-grey border), and transparency glitches on focus change on Sonoma.

**Why it happens:** Tauri v2 has an open bug where transparency flags are not correctly preserved through the bundler pipeline on macOS ([tauri#13415](https://github.com/tauri-apps/tauri/issues/13415)). Behavior also diverges between v1 and v2 — configs that worked in v1 silently fail in v2 ([tauri#8308](https://github.com/tauri-apps/tauri/issues/8308)). Rounded corners interact badly with transparency ([tauri#9287](https://github.com/tauri-apps/tauri/issues/9287), [tauri#3481](https://github.com/tauri-apps/tauri/issues/3481)).

**Consequences:** The transparent overlay HUD mode — one of three headline UI modes in the PRD — ships broken to 100% of macOS users. Dev-vs-prod divergence means the bug is invisible until release.

**Prevention:**
- Test the transparent overlay mode **in a production-bundled `.dmg`**, not just `tauri dev`, before declaring the feature complete.
- Add a CI step that builds the DMG and opens it in a VM/simulator screenshot test.
- Follow [tauri#13415](https://github.com/tauri-apps/tauri/issues/13415) and pin to a Tauri version known to work for your specific combination (transparent + decorations:false + titleBarStyle).
- Have a fallback: if transparency can't be made reliable, ship the overlay mode as "frameless but opaque with low-opacity blur" using `NSVisualEffectView` via tauri-plugin-window-state or a custom plugin.

**Detection:**
- Every release should boot the packaged binary and screenshot the overlay on all three platforms.
- User reports of "my HUD looks white" on first install of a release build.

**Phase mapping:** Phase covering HUD rendering / UI modes. Add "bundled-build smoke test" to the DoD checklist.

---

### Pitfall 2: Unix Domain Sockets in Rust's `std` Don't Work on Windows (Still)

**What goes wrong:** The architecture specifies per-session binding at `~/.vibe-copilot/sessions/<session_id>.sock`. On Windows, `std::os::unix::net::UnixListener` does not exist. Naively targeting Windows will fail at compile time; naively using `tokio::net::UnixListener` will compile on Windows only with specific features and breaks in subtle ways.

**Why it happens:** Although Windows 10 1803+ supports `AF_UNIX` at the OS level ([devblogs.microsoft.com](https://devblogs.microsoft.com/commandline/af_unix-comes-to-windows/)), Rust's standard library still only exposes `UnixListener`/`UnixStream` on Unix as of April 2026. An unstable `windows_unix_domain_sockets` feature is in flight ([rust#147335](https://github.com/rust-lang/rust/pull/147335)), but it's not stable. The split between std (Unix) and the `uds_windows` crate (Windows) creates friction with tokio/mio that many crates rely on.

**Consequences:** Windows x86_64 is an explicit v1 distribution target. If sockets aren't handled portably, Windows ships broken, or the team discovers this in week 4 and pivots the IPC layer mid-project.

**Prevention:**
- **Decide the IPC abstraction before writing any socket code.** Options, ranked:
  1. **Use `interprocess` crate** (provides unified named-pipe + Unix socket abstraction across Windows/Mac/Linux). Recommended.
  2. Use named pipes on Windows (`\\.\pipe\vibe-copilot-<sid>`) and Unix sockets elsewhere behind a `#[cfg]`-gated `trait IpcEndpoint`.
  3. Use `uds_windows` + tokio on Windows — viable but has rough edges and autobind isn't supported on Windows.
- Choose the socket abstraction before the daemon starts binding anywhere and wrap it in a single `Endpoint` trait so the call sites are platform-agnostic.
- Do not assume that `tokio::net::UnixListener` "just works" on Windows — it does not in stable tokio as of 2026-04.

**Detection:**
- CI matrix includes Windows x86_64 from day one. Do not defer Windows to "later."

**Phase mapping:** Whatever phase introduces the daemon IPC layer (likely Phase 1 or 2). Must be decided in the architecture spike, not during implementation.

---

### Pitfall 3: Compact Fires Mid-Tool-Call — Data Loss or Hung Session

**What goes wrong:** The orchestrator detects a phase boundary via `phase_complete` MCP call, injects the plan-mode summary prompt, waits 90s, and runs templated `/compact`. But what if:
- Claude is mid-`Bash` tool call when the 90s timer fires?
- Claude is mid-`Edit` of a 50-file refactor?
- The user typed a new message during the 90s window?
- Another PreToolUse fires during the waiting window?

**Why it happens:** `/compact` in Claude Code compresses the conversation history. Claude Code has built-in race condition handling (retroactive compact on `prompt_too_long`), but a *host-initiated* `/compact` injection sent while the tool-use loop is active is a different code path and not documented as safe. Tool use IDs correlate PreToolUse/PostToolUse, but there's no guarantee that an externally-injected slash command slides cleanly between them.

**Consequences:**
- Compact destroys in-flight tool state → Claude resumes in a post-compact context thinking the tool call completed when it didn't.
- Compact blocked by active tool → the autonomous compaction feature silently stops firing at exactly the boundary it was designed for.
- Double-compact: user manually compacts during the 90s wait, then the orchestrator fires its templated /compact against an already-compacted context → data loss.

**Prevention:**
- **Track tool-use state from hook stream.** Maintain a counter: `active_tool_calls = seen_PreToolUse - seen_PostToolUse`. Only fire `/compact` when `active_tool_calls == 0`.
- **Listen for UserPromptSubmit during the 90s wait.** If the user submits anything, abort the compact cycle and log "user interruption — compact deferred."
- **Listen for PreCompact during the 90s wait.** If CC itself fires auto-compact (or the user manually invokes `/compact`), abort ours — the `PreCompact` hook receives `trigger` field (`"auto"` vs `"manual"`) which disambiguates.
- **Idempotency key per compact.** Log compact events to `compacts.jsonl` with a ULID; refuse to schedule a second compact within N seconds of one starting.
- **Hard timeout + rollback.** If the compact command doesn't produce a PostCompact-equivalent signal within 120s, treat the compact as failed and mark state `UNKNOWN` rather than blindly trusting it.

**Detection:**
- Structured compact log per session: start time, trigger reason, active_tool_calls at fire time, user_interrupted flag, duration, outcome.
- Integration test that simulates tool-use-in-flight + phase_complete and asserts no race.

**Phase mapping:** Compact orchestrator phase. This is the single highest-risk feature in the PRD — invest the most testing budget here.

---

### Pitfall 4: Session-ID Discovery Is Fragile — Multiple Ways to Drift

**What goes wrong:** The architecture depends on associating three data streams for one session: (a) the MCP stdio connection, (b) the hook events coming in by socket, (c) the JSONL transcript being tailed at `~/.claude/projects/<project-hash>/<session-id>.jsonl`. If the session ID doesn't line up across all three, metrics are wrong, the HUD attaches to the wrong session, and compact fires against the wrong context.

**Why it happens:**
- The MCP stdio server has no intrinsic knowledge of the Claude Code session ID — it's a child process spawned by CC. Session ID must arrive via a tool call argument, env var, or the initial hook event.
- Hook events include `session_id` in stdin JSON (confirmed — see [hooks reference](https://code.claude.com/docs/en/hooks)), but the SessionStart hook fires *before* the MCP server is initialized in some configurations.
- CC can restart/resume sessions, and resumed sessions reuse the old UUID — but the MCP server gets a fresh child process. Race on re-binding sockets.
- On macOS, the `<project-hash>` in `~/.claude/projects/` is derived from the cwd; if the user `cd`s or uses worktrees, multiple transcript files may map to one logical "project" and vice versa.

**Consequences:**
- HUD shows burn rate for the wrong session. Token % reads zero or random.
- `/compact` fires against a session the user thought was idle.
- Multi-session mode (per-session HUD pop-ups) spawns duplicate HUDs or attaches two HUDs to one session.

**Prevention:**
- **Single source of truth: SessionStart hook.** Always wait for the `SessionStart` hook event to land before binding the per-session socket. The hook gives `session_id` + `transcript_path`. Don't guess from the filesystem.
- **MCP server receives session_id via tool arg.** Every MCP tool in the skill (`phase_start`, `phase_complete`, `request_compact`, `session_state`) takes `session_id` as a required parameter, populated by the skill from a `$SESSION_ID` template variable the skill reads from the environment or from a side-channel file written by the SessionStart hook.
- **Reconciliation pass.** On daemon startup, walk `~/.vibe-copilot/sessions/*.sock`, ping each, and kill sockets whose owning CC process no longer exists.
- **Detect JSONL re-opens.** On macOS, if the transcript inode changes or `tail -F` semantics trigger (see Pitfall 13), reconnect and replay missed events from the new file's start.
- **Log mapping for debuggability.** `~/.vibe-copilot/sessions/<sid>.json` contains `{pid, transcript_path, cwd, mcp_connected_at, hook_connected_at}` so when things drift you can diagnose which stream is out of sync.

**Detection:**
- Heartbeat log: every 30s, daemon writes "session X observed: N hooks, M MCP calls, transcript at line L." Divergence is obvious.
- Add an `Inconsistent` UI state in the HUD that displays when the three streams disagree.

**Phase mapping:** Session lifecycle / discovery phase. Must be rock-solid before multi-session features (v1 per-session HUD) can be trusted.

---

### Pitfall 5: macOS Notarization Breaks When Bundling External Binaries (Sidecars)

**What goes wrong:** The Tauri HUD bundle includes the Rust daemon binary as an externalBin (or sidecar). `tauri build` fails to notarize because the sidecar is not signed with a Developer ID, or is signed with the wrong entitlements, and Apple's notary service rejects the submission.

**Why it happens:** This is an active, well-documented Tauri v2 bug ([tauri#11992](https://github.com/tauri-apps/tauri/issues/11992)). Every child binary in `Contents/MacOS/` must be individually codesigned with `--options runtime` and matching entitlements. Tauri's bundler does this for the main app but is inconsistent for externalBin on v2.

**Consequences:** You can't distribute on macOS. Gatekeeper blocks the app for everyone except the developer. Enter the 1-hour-plus notarization retry cycle ([tauri#8630](https://github.com/tauri-apps/tauri/discussions/8630)). Blocks release.

**Prevention:**
- **Don't bundle the daemon inside the Tauri app bundle if you can avoid it.** Install the daemon separately via Homebrew / cargo install / a pkg installer. The Tauri app connects to it via Unix socket. This sidesteps the entire sidecar-notarization minefield.
- If bundling is required: manually codesign the daemon binary with `codesign --force --timestamp --options runtime --entitlements entitlements.plist --sign "Developer ID Application: NAME" path/to/daemon` *before* `tauri build` runs, and have an `afterBundle` hook verify.
- Apple Developer Program ($99/yr) is required. Free accounts cannot notarize.
- Use App Store Connect API key auth (not Apple ID password) for CI reliability.
- Budget 1-3 hours for first notarization; cache the result. Submit from CI, not from a laptop that might sleep.

**Detection:**
- Pre-release: run `spctl --assess --verbose /path/to/Vibe\ Copilot.app` on a clean Mac (or VM that has never run the app). "accepted source=Notarized Developer ID" is the only passing state.
- `codesign --verify --deep --strict --verbose=2` must exit 0.

**Phase mapping:** Distribution / release automation phase. Start notarization setup early — Apple review and enrollment takes days.

---

### Pitfall 6: Tree-Sitter Grammar Versions Drift Between Parsers

**What goes wrong:** AST-aware pruning requires tree-sitter + grammars for every language the user might be coding in (Python, TypeScript, Rust, Go, JS, etc.). When you try to depend on `tree-sitter-python` + `tree-sitter-typescript` + `tree-sitter-rust` in a single Rust workspace, you discover they pin different versions of `tree-sitter` itself, and cargo refuses to resolve the workspace.

**Why it happens:** Grammar crates are maintained independently and update their `tree-sitter` dependency lazily. Version 0.21.0 of `tree-sitter` broke compatibility with older bindings ([tree-sitter#3095](https://github.com/tree-sitter/tree-sitter/issues/3095)). Some grammars generate 60MB of C source code that needs `cc` during `cargo install` — ballooning build time.

**Consequences:**
- Can't support the language mix users actually have open in CC without a workspace-level hack.
- `cargo install vibe-copilot` takes 10+ minutes because cc compiles megabytes of grammar C files.
- Tree-sitter may mis-parse (or silently fail) specific constructs in languages like C++ that need type info; pruning logic that assumes "parse always succeeds" drops valid code.

**Prevention:**
- **Use a pre-built grammar pack.** [`tree-sitter-language-pack`](https://github.com/kreuzberg-dev/tree-sitter-language-pack) bundles 305+ languages with consistent tree-sitter versions. One dep, no version drift, no cc-build-time issue from your side.
- **Cap languages for v1.** Pick top 6 by CC user base: TypeScript, JavaScript, Python, Rust, Go, Markdown. Ship "unsupported language" as a no-op prune (passthrough) rather than a hard error.
- **Pre-compile grammars into the binary** via build.rs, rather than depending on dynamic loading. This moves the cc-compile cost to one-time release builds, not `cargo install`.
- **Treat parse failures as "do not prune."** Never let a parse error delete user code. Fall back to passthrough.

**Detection:**
- Corpus test: take 500 real-world files across supported languages, parse them, assert zero crashes and >95% clean parse rate.
- Golden-file tests for pruning: input file → expected pruned output. Catches silent pruning regressions when grammars update.

**Phase mapping:** AST pruning phase. Also informs Phase 0 / distribution — cargo install build time is a distribution concern.

---

## Moderate Pitfalls

### Pitfall 7: Hook Delivery Is Best-Effort, Not Guaranteed

**What goes wrong:** PreToolUse and PostToolUse are expected to fire on every tool call, but there's a documented bug where these events sporadically don't fire while other hooks work fine ([anthropics/claude-code#6305](https://github.com/anthropics/claude-code/issues/6305)). Also: multiple hooks for the same event run in parallel with no guaranteed ordering. The Stop-hook stdin isn't delivered on Windows PowerShell 5.1 ([anthropics/claude-code#46601](https://github.com/anthropics/claude-code/issues/46601)). Non-zero exit codes from hooks can block CC entirely ([anthropics/claude-code#4809](https://github.com/anthropics/claude-code/issues/4809)).

**Prevention:**
- **Treat hooks as observations, not transactions.** The `active_tool_calls` counter (Pitfall 3) must self-heal: if it drifts, reconcile periodically by scanning the transcript JSONL ground truth rather than trusting hook deltas.
- **Hooks must always exit 0.** Our hook receiver sends the JSON payload over the socket and exits 0 unconditionally. Never let a failed socket connection or parse error propagate to CC as exit-2, or you hang the user's session.
- **Timeout the socket send.** If the daemon is down or the socket write blocks, the hook script gives up after 200ms and exits 0. User's CC session must never be slowed by vibe-copilot.
- **Log-then-socket pattern.** Hook writes to `~/.vibe-copilot/hooks-buffer/<sid>.jsonl` first, then notifies the daemon. On daemon restart, replay the buffer. Hooks never lose data just because the daemon was down.

**Phase mapping:** Hook ingestion phase. Codify the "exit 0 always, timeout fast" rule in the hook shim before writing any business logic.

---

### Pitfall 8: Daemon-Down Scenarios Are the Ambient State, Not an Exception

**What goes wrong:** User updates the daemon (brew upgrade), user reboots, Mac puts the daemon to sleep, launchd kills it for using too much memory. The hook script, MCP server, and HUD all assume the daemon is up.

**Prevention:**
- **Every hook/MCP/HUD component degrades gracefully when the daemon is absent.** Hook fails to connect → exit 0 silently. HUD shows "Disconnected" badge, not a crash. MCP returns `{error: "daemon unavailable"}` quickly rather than timing out on `mcp tool call timeout` (default 60s — see rmcp docs).
- **Auto-start daemon from the HUD.** On HUD launch, check if the daemon is running; if not, spawn it. Use a PID file at `~/.vibe-copilot/daemon.pid` with fcntl lock to prevent double-start.
- **Buffer unsent hook events on disk** (see Pitfall 7). Replay on reconnect.
- **Supervise with OS primitives.** launchd (macOS), systemd --user (Linux), Task Scheduler / ServiceController (Windows). Use the `service-manager` crate or explicit per-platform install scripts; don't reinvent supervision in Rust.

**Phase mapping:** Daemon lifecycle / process management phase.

---

### Pitfall 9: Status Line / Polling Token Counts Disagree With Hook Counts

**What goes wrong:** The PRD mentions displaying session % and context window %. There are (at least) three sources of token counts in Claude Code, and they actively disagree: (a) the status line's `used_percentage` (input-only), (b) `input_tokens + cache_creation_input_tokens + cache_read_input_tokens + output_tokens` from hooks/JSONL (cumulative), (c) `/status` command polling (current state). See [anthropics/claude-code#21351](https://github.com/anthropics/claude-code/issues/21351) — CC itself has bugs where percentage disagrees with shown token numbers.

Also: different models count tokens differently. Opus 4.7 returns a different token count than Opus 4.6 for the same text. Sonnet 4.6 has context-awareness built in (tracks its own remaining budget); older variants don't.

**Prevention:**
- **Pick one source of truth for each metric and document it.** Context window %: use `used_percentage` from the Claude Code state, not a derived computation. Total tokens: sum from JSONL transcript (ground truth).
- **Detect model from JSONL** per-message and apply model-specific token counting if you must estimate. Don't assume one tokenizer.
- **Display "estimated" vs "authoritative" visually.** If your metric is derived/estimated, label it with a `~` or lighter color so users don't chase 1% discrepancies.
- **For burn rate (tokens/min), compute over a rolling window from JSONL timestamps**, not from hook frequencies (hooks are per-tool, not per-token).

**Phase mapping:** Metrics engine phase. Write a single `MetricsSource` enum that names exactly where each number comes from — never blend sources without a derivation trail.

---

### Pitfall 10: JSONL Tailing Behaves Differently on Each Platform

**What goes wrong:** The daemon tails `~/.claude/projects/<project-hash>/<session-id>.jsonl` to extract token counts and verify hook data. Platform differences:
- **macOS/Linux:** `tail -f` (by fd) continues after rename; `tail -F` (by path) reopens. Inode-based following survives rotation.
- **Windows:** No `tail -F` semantics in PowerShell; `Get-Content -Wait` stays attached to the old file after rotation and the new file is ignored.
- **All platforms:** JSONL is append-only (good), but CC can rewrite transcripts in some edge cases (resumes, branches). Partial writes mid-line are possible if you read concurrently with CC's write.

**Prevention:**
- **Use a proper cross-platform file watcher library** — `notify` crate handles inotify/FSEvents/ReadDirectoryChangesW. Don't shell out to `tail`.
- **Read by byte offset, not by line count.** Store last-read offset per session. Read from offset → EOF, parse complete lines, leave trailing partial line in buffer.
- **Handle incomplete trailing lines.** Try to parse each line as JSON; if parse fails on the last line, it's probably mid-write — wait and retry.
- **Detect rotation** via inode change (Unix) or FileID (Windows) — reopen and replay from start if the active file is no longer the one we had open.

**Phase mapping:** Transcript ingestion phase.

---

### Pitfall 11: Tauri IPC Chokes on Large Payloads

**What goes wrong:** The HUD requests metrics from the Rust daemon over Tauri IPC. If you send the full session transcript or a fat metrics snapshot (>few KB) as a JSON payload through `invoke()`, IPC becomes the bottleneck ([tauri#5690](https://github.com/tauri-apps/tauri/discussions/5690)) — everything is JSON-serialized/deserialized through the webview bridge.

**Prevention:**
- **Send metric *deltas*, not full snapshots.** Only changed fields.
- **Use the Tauri v2 `Channel` API** for streaming metric updates from Rust → frontend. One-way, low-overhead, efficient.
- **Use Raw Requests / ArrayBuffers** for any payload >4KB ([tauri#13405](https://github.com/tauri-apps/tauri/issues/13405)).
- **Keep the HUD thin.** The HUD renders what the daemon pushes; no business logic in the webview side means less data needs to cross IPC.

**Phase mapping:** HUD / daemon wire protocol phase.

---

### Pitfall 12: menubar-app Lifecycle — NSStatusItem Drops If Not Retained, LSUIElement Is Required

**What goes wrong:** The menubar mode icon briefly appears on app launch then vanishes. Or: the app icon shows up in the Dock, which looks wrong for a menubar utility. Or: fullscreen apps hide the menu bar, and the user can't see vibe-copilot until they leave fullscreen.

**Why it happens:**
- `NSStatusItem` must be held in a strong reference; if it's a local variable it deallocates at the end of `applicationDidFinishLaunching`.
- Missing `LSUIElement=true` in Info.plist → the app shows a Dock icon and gets treated as a regular foreground app.
- Fullscreen apps hide menu bar by design; there's an open feedback issue ([fba#457](https://github.com/feedback-assistant/reports/issues/457)).

**Prevention:**
- Follow the [`tauri-macos-menubar-app-example`](https://github.com/ahkohd/tauri-macos-menubar-app-example) — verified working pattern.
- Set `LSUIElement=true` in `tauri.conf.json` `bundle.macOS.infoPlist`.
- Hold the `NSStatusItem` in a static / application-lifetime state via Tauri's state management — never as a local.
- Document the "fullscreen hides menu bar" limitation; users who want visibility in fullscreen should use the overlay mode instead.

**Phase mapping:** UI modes phase.

---

### Pitfall 13: PreCompact Hook Timing Is Subtle — Blocking It Has Different Effects

**What goes wrong:** The daemon subscribes to `PreCompact` to know when CC has auto-compacted (to avoid double-compacting). But: blocking PreCompact has asymmetric effects. If auto-compact was *proactive* (pre-limit), blocking skips it and the conversation continues unchanged. If auto-compact was *reactive* (already got `prompt_too_long`), blocking surfaces that error to the user and their turn fails ([hooks reference](https://code.claude.com/docs/en/hooks)). Also: PreCompact was reported to not fire when `/compact` runs manually ([anthropics/claude-code#13572](https://github.com/anthropics/claude-code/issues/13572)) — may or may not be fixed by the date of your build.

**Prevention:**
- **Never block PreCompact.** Always exit 0 from the PreCompact hook; use it purely as an observation signal.
- **Use the `trigger` field** (`"auto"` vs `"manual"`) in the PreCompact stdin payload to disambiguate who initiated it.
- **Don't assume PreCompact fires for every compact.** Cross-check by also observing transcript shrinkage (message count drops sharply) as a fallback detection signal.

**Phase mapping:** Hook ingestion / compact orchestrator.

---

### Pitfall 14: `cargo install` Is a 5-10 Minute Build

**What goes wrong:** The PRD lists `cargo install` as a distribution channel alongside GitHub Releases and Homebrew. Users try `cargo install vibe-copilot` and wait 8 minutes while tokio, rmcp, tree-sitter-languages, tauri-runtime, and serde all compile from source. Many give up and file "installer is broken" bugs.

**Why it happens:** The dependency tree for a Rust daemon with MCP + tree-sitter + tokio + Tauri is large. Tree-sitter grammar crates each trigger cc compiles. No prebuilt binaries via cargo install by design.

**Prevention:**
- **Recommend Homebrew / GitHub Releases as primary.** `cargo install` is for Rust developers only — document the expected build time in the README (e.g., "cargo install takes 5-10 min; prefer `brew install` for quick setup").
- **Publish two crates:** `vibe-copilot-daemon` (just the daemon — no Tauri) and keep the HUD outside cargo (Tauri apps aren't `cargo install`-friendly anyway). Daemon-only install is smaller.
- **Minimize features.** Use `default-features = false` on everything; add feature flags like `--features full-grammar-pack` so users can trade features for build time.
- **Pre-compile tree-sitter grammars via build.rs** and consider `sccache`-enabled CI to share the pain.

**Phase mapping:** Distribution phase.

---

## Minor Pitfalls

### Pitfall 15: Homebrew Tap Bottles vs Build-From-Source

**What goes wrong:** Without bottles, every `brew install vibe-copilot` triggers a 10-minute Rust compile on the user's Mac. With bottles, every release needs `brew bottle` per architecture (arm64, x86_64) and SHA256 maintenance.

**Prevention:**
- Ship **prebuilt binaries as release tarballs** and have the Homebrew formula download + verify them via SHA256 (no `brew bottle` required, no compile on user's Mac).
- Automate formula updates from GitHub Releases via a GitHub Action that bumps version + SHA256 on release.
- Use `goreleaser`-style tooling (`cargo-dist`) if workflow fits.

**Phase mapping:** Distribution automation phase.

---

### Pitfall 16: Tauri WebView Memory Creep at Idle

**What goes wrong:** The HUD is long-running (always on). Tauri v2 on macOS/Linux uses WebKit; idle memory grows over days if JS bindings, event listeners, or chart libraries leak.

**Prevention:**
- Keep the HUD UI minimal — ideally no heavy chart library; render bars/gauges with SVG primitives.
- Explicitly `unlisten` Tauri event listeners in component unmount.
- Run a memory regression test: launch HUD, idle for 4 hours, assert RSS < 200MB.
- Restart the HUD webview periodically (every 24h) as a last-resort mitigation.

**Phase mapping:** HUD implementation phase.

---

### Pitfall 17: Phase-Complete Heuristic Fallback Has False Positives

**What goes wrong:** The fallback heuristic is "`Phase N complete`" string match on Claude's output. Users will say "ok phase 2 complete, moving on" conversationally without wanting a compact. Or the heuristic matches in code comments, markdown, or quoted text.

**Prevention:**
- Only match when the string appears at the *end* of an assistant message, on its own line, with an optional preceding bullet/checkbox, and no code-fence wrapping.
- Require a minimum tool-use count since the last phase (>5 tool calls) before honoring the heuristic — prevents rapid false positives.
- Make the heuristic **opt-in** per session; MCP-driven detection is the default and fallback must be enabled deliberately.
- Log every fallback trigger with context, and provide a "this was wrong" button in the HUD for post-hoc tuning.

**Phase mapping:** Phase detection phase.

---

### Pitfall 18: MCP Tool Call Timeouts in Long-Running Operations

**What goes wrong:** `rmcp` (and MCP in general) enforces strict timeouts: 10s for initialize, 30s for list_tools, 60s default for tool call execution. If `request_compact` takes 90s (our documented wait window), the MCP call times out and CC reports the tool as failed even though the compact proceeds.

**Prevention:**
- **`request_compact` returns immediately** (fire-and-forget) with a `request_id`. The compact runs async in the daemon.
- The MCP tool response is `{status: "scheduled", request_id: "..."}`, not the compact result.
- Clients can poll `session_state` for compact status if they care.
- Never have an MCP tool that blocks for >30s. MCP is RPC, not a long-running workflow framework.

**Phase mapping:** MCP server phase.

---

## Phase-Specific Warnings

| Phase Topic | Likely Pitfall | Mitigation |
|---|---|---|
| Foundation / scaffolding | Windows IPC choice (Pitfall 2) | Use `interprocess` crate; pick before writing code |
| Daemon IPC layer | Hook buffer-and-retry (Pitfall 7, 8) | Disk buffer + short timeout on hook send |
| Transcript ingestion | Cross-platform tail semantics (Pitfall 10) | Use `notify` crate + byte-offset reads |
| MCP server | Tool-call timeouts (Pitfall 18) | Fire-and-forget for any operation >1s |
| Phase detection | Heuristic false positives (Pitfall 17) | Strict pattern match; opt-in fallback only |
| Compact orchestrator | Mid-tool-call compact (Pitfall 3) | `active_tool_calls` counter + interruption abort |
| Session discovery | Three-stream drift (Pitfall 4) | SessionStart-hook as single source of truth |
| AST pruning | Grammar version drift (Pitfall 6) | Use `tree-sitter-language-pack`; cap languages v1 |
| Metrics engine | Token count divergence (Pitfall 9) | Document each metric's source; label estimates |
| HUD rendering | Transparent window DMG bug (Pitfall 1) | Test bundled build, not dev build |
| HUD IPC | Large payload overhead (Pitfall 11) | Channel API + deltas |
| menubar mode | LSUIElement + NSStatusItem (Pitfall 12) | Follow tauri-macos-menubar-app-example |
| HUD long-running | WebView memory creep (Pitfall 16) | Minimal UI, unlisten cleanup, idle-memory regression test |
| Distribution / release | Notarization + sidecars (Pitfall 5) | Install daemon separately; don't bundle in .app |
| Distribution / release | `cargo install` slow (Pitfall 14) | Document as dev path; prefer brew/releases |
| Distribution / release | Homebrew bottles (Pitfall 15) | Ship prebuilt tarballs + auto-formula-bump action |
| Hook + PreCompact | Blocking has asymmetric effect (Pitfall 13) | Never block PreCompact; pure observation |

---

## What I Might Have Missed

- **Windows-specific distribution:** code signing on Windows has its own pitfalls (EV certs for SmartScreen reputation, no notarization equivalent but similar Defender friction). Not deeply researched — worth a dedicated follow-up.
- **Linux distribution fragmentation:** AppImage vs Flatpak vs .deb vs .tar.gz. The PRD lists Linux x86_64 but not a packaging format. Assume .tar.gz + .deb for Ubuntu-likes for v1.
- **CC plugin API stabilization:** the architecture explicitly rejects CC-plugin + sidecar as unstable, but if the plugin API stabilizes mid-project, there may be pressure to migrate. Keep the daemon's contract with CC narrow (only hooks + MCP) so a future plugin wrapper is additive, not a rewrite.
- **Observability of the daemon itself:** no pitfall listed yet, but you'll want structured logs (`tracing` + `tracing-subscriber`) from day one; tracking down the Pitfall 4-style drift bugs without them is miserable.

---

## Sources

High-confidence (official docs, primary issues):

- [Tauri v2 Window Customization](https://v2.tauri.app/learn/window-customization/)
- [Tauri v2 macOS Code Signing](https://v2.tauri.app/distribute/sign/macos/)
- [Tauri v2 IPC](https://v2.tauri.app/concept/inter-process-communication/)
- [Claude Code Hooks Reference](https://code.claude.com/docs/en/hooks)
- [MCP Debugging](https://modelcontextprotocol.io/docs/tools/debugging)
- [AF_UNIX comes to Windows - Microsoft Devblog](https://devblogs.microsoft.com/commandline/af_unix-comes-to-windows/)
- [Tree-sitter Rust bindings](https://docs.rs/tree-sitter)
- [LSUIElement - CocoaDev](https://cocoadev.github.io/LSUIElement/)

GitHub issues (primary-source bug reports):

- [tauri#13415 — Transparent Webview Windows Lose Transparency After DMG Build](https://github.com/tauri-apps/tauri/issues/13415)
- [tauri#11992 — Codesigning/notarization with externalBin](https://github.com/tauri-apps/tauri/issues/11992)
- [tauri#8255 — Transparent window glitch on macOS Sonoma](https://github.com/tauri-apps/tauri/issues/8255)
- [tauri#5690 — IPC Improvements discussion](https://github.com/tauri-apps/tauri/discussions/5690)
- [rust#56533 — Unix domain sockets on Windows](https://github.com/rust-lang/rust/issues/56533)
- [rust#147335 — std::os::windows::net Unix-domain socket support PR](https://github.com/rust-lang/rust/pull/147335)
- [anthropics/claude-code#6305 — Post/PreToolUse Hooks Not Executing](https://github.com/anthropics/claude-code/issues/6305)
- [anthropics/claude-code#4809 — PostToolUse Exit Code 1 Blocks Claude](https://github.com/anthropics/claude-code/issues/4809)
- [anthropics/claude-code#46601 — Stop hook stdin on Windows PowerShell](https://github.com/anthropics/claude-code/issues/46601)
- [anthropics/claude-code#13572 — PreCompact hook not triggered by /compact](https://github.com/anthropics/claude-code/issues/13572)
- [anthropics/claude-code#21351 — Status bar token count inaccurate](https://github.com/anthropics/claude-code/issues/21351)
- [tree-sitter#3095 — Versioning Conflict for Grammars' Rust Bindings](https://github.com/tree-sitter/tree-sitter/issues/3095)

Secondary sources (verified community reports, patterns):

- [Shipping a Production macOS App with Tauri 2.0](https://dev.to/0xmassi/shipping-a-production-macos-app-with-tauri-20-code-signing-notarization-and-homebrew-mc3)
- [tauri-macos-menubar-app-example](https://github.com/ahkohd/tauri-macos-menubar-app-example)
- [Tree-sitter language pack](https://github.com/kreuzberg-dev/tree-sitter-language-pack)
- [uds_windows crate](https://crates.io/crates/uds_windows)
- [service-manager crate](https://docs.rs/service-manager/latest/service_manager/)
- [Tips For Faster Rust Compile Times — corrode](https://corrode.dev/blog/tips-for-faster-rust-compile-times/)
- [How to MCP — Simplescraper](https://simplescraper.io/blog/how-to-mcp)
