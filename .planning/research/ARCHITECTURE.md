# Architecture Patterns

**Domain:** Claude Code companion HUD (Rust daemon + Tauri v2 UI)
**Researched:** 2026-04-19
**Overall confidence:** MEDIUM-HIGH (hooks/MCP verified against official docs; some internal design choices are recommendations not mandates)

## Recommended Architecture

```
                       ┌──────────────────────────────────────────┐
                       │         Claude Code CLI session          │
                       │  (one process per user conversation)     │
                       └──┬─────────────────┬────────────────┬────┘
                          │                 │                │
        hooks fire stdin  │  stdio pipe     │  appends to    │
        JSON per event    │  to child MCP   │  transcript    │
                          ▼                 ▼                ▼
         ┌───────────────────────┐  ┌──────────────┐  ┌──────────────────────┐
         │ vibe hook (CLI exec)  │  │ vibe mcp     │  │ ~/.claude/projects/  │
         │  small wrapper binary │  │ (stdio srv)  │  │  <proj>/<sid>.jsonl  │
         │  forwards to daemon   │  │ spawned by CC│  │  (Claude writes)     │
         └──────────┬────────────┘  └──────┬───────┘  └──────────┬───────────┘
                    │                      │                     │
                    │  UDS write           │  UDS forward        │  notify-rs
                    │  ~/.vibe-copilot/    │  phase_* calls      │  watches mtime
                    │    daemon.sock       │                     │
                    ▼                      ▼                     ▼
         ┌────────────────────────────────────────────────────────────────────┐
         │                     vibe-copilot daemon (Rust)                    │
         │                        (single long-running process)              │
         │                                                                    │
         │  ┌─────────────┐  ┌────────────┐  ┌───────────────┐  ┌──────────┐ │
         │  │  Ingress    │  │  Session   │  │   JSONL       │  │ Metrics  │ │
         │  │  layer      │→ │  registry  │← │   tailer      │→ │ aggregat │ │
         │  │  (UDS srv)  │  │            │  │  (notify-rs)  │  │ (ring    │ │
         │  └─────────────┘  └─────┬──────┘  └───────┬───────┘  │  buffers)│ │
         │                         │                 │          └────┬─────┘ │
         │                         ▼                 ▼               │       │
         │                  ┌─────────────────────────────┐           │       │
         │                  │   per-session actor task    │           │       │
         │                  │   (one tokio task/session)  │◀──────────┘       │
         │                  │                             │                   │
         │                  │  ┌──────────┐ ┌──────────┐ │                   │
         │                  │  │ compact  │ │  AST     │ │                   │
         │                  │  │ orch FSM │ │ pruner   │ │                   │
         │                  │  └──────────┘ └──────────┘ │                   │
         │                  └──────────────┬──────────────┘                   │
         │                                 │                                  │
         │                                 ▼  broadcast::Sender<Event>        │
         │  ┌────────────────────────────────────────────────────────────┐   │
         │  │      HUD bridge (Tauri sidecar mgr + event emit)          │   │
         │  └────────────────────────────────────────────────────────────┘   │
         └────────────────────────────────────────┬──────────────────────────┘
                                                  │
                              Tauri IPC (Channel) │  stdout JSONL stream
                                                  │  (sidecar events)
                                                  ▼
                                  ┌──────────────────────────────┐
                                  │   Tauri v2 HUD (webview)     │
                                  │   - menubar TrayIcon         │
                                  │   - dockable sidebar window  │
                                  │   - transparent overlay      │
                                  │   React/Svelte panels        │
                                  └──────────────────────────────┘
```

**Topology summary:** One daemon process, one Tauri app process (which spawns the daemon as a sidecar). CC sessions connect via short-lived hook exec + long-lived MCP stdio children. Per-session state isolated in actor tasks sharing a single UDS endpoint rather than per-session sockets.

### Component Boundaries

| Component | Responsibility | Input | Output | Communicates With |
|-----------|---------------|-------|--------|-------------------|
| **Tauri app (host)** | Launch daemon as sidecar, manage tray icon, own webview windows | User clicks, daemon events | Window rendering, tray menu | Daemon (stdin/stdout + Tauri Channel), WebView |
| **HUD webview** | Render panels (usage, rate, tokens/min, context, phase) | Tauri `listen` events | User interactions | Tauri app via `invoke`/`listen` |
| **Daemon ingress (UDS server)** | Accept hook/MCP messages, demux by session_id | JSON frames on `~/.vibe-copilot/daemon.sock` | ack / injected context | Session registry |
| **Session registry** | Own a map `session_id → actor handle` (`DashMap<Uuid, mpsc::Sender<SessionEvent>>`) | Hook frames, JSONL events | Routes events to actors | All session actors |
| **Per-session actor** | Hold mutable state for one CC session; run compact FSM | `SessionEvent` messages | Metric updates, injected context | Metrics, AST pruner, compact orchestrator |
| **JSONL tailer** | Watch `~/.claude/projects/**/*.jsonl`, parse appended lines | Filesystem events (notify-rs) | Parsed transcript entries per session_id | Session registry |
| **Metrics aggregator** | Tokens/min, burn rate, context %, weekly rate-limit roll-up | Transcript entries, hook events | Snapshot broadcasts | HUD bridge |
| **AST pruner** | tree-sitter parse of code blobs, produce tag map, collapse to skeleton | Raw file contents or transcript tool results | Pruned placeholder ("<file.rs: fn a(); struct B;>") | Compact orchestrator |
| **Compact orchestrator** | Typestate FSM: `Idle → PhaseCompleteSignaled → SummaryInjected → WaitingForPlan → CompactTemplated → Compacting → Idle` | `phase_complete` MCP call or heuristic trigger | `additionalContext` to inject on next hook, `/compact` invocation strategy | AST pruner, metrics |
| **MCP stdio server** | Expose `phase_start`, `phase_complete`, `request_compact`, `session_state` tools to CC | stdin JSON-RPC from CC | stdout JSON-RPC responses, forwards to daemon UDS | Daemon (UDS client) |
| **Hook wrapper** (tiny binary) | Launched by CC per hook event, reads stdin, connects to daemon UDS, returns hook JSON on stdout | Claude Code hook JSON on stdin | Hook output JSON (`hookSpecificOutput.additionalContext`) | Daemon (UDS client) |
| **HUD bridge** | Convert internal events to Tauri-emittable payloads, rate-limit to ~10 Hz | `broadcast::Receiver<Event>` | `app.emit("hud://tick", snapshot)` | Tauri webview |

### Data Flow

**Passive observation path (hooks + JSONL):**
```
CC session writes to ~/.claude/projects/<proj>/<sid>.jsonl
  → notify-rs fires ModifyEvent
  → JSONL tailer seeks to last-known offset, parses new lines
  → parsed TranscriptEntry sent on mpsc to session registry
  → registry routes to per-session actor
  → actor updates metrics ring buffer
  → metrics aggregator publishes snapshot on broadcast channel
  → HUD bridge emits to Tauri webview at ≤10 Hz
```

**Active signal path (MCP phase_complete):**
```
Claude calls mcp__vibe__phase_complete({ phase: "3", summary: "..." })
  → vibe-mcp (stdio child of CC) parses JSON-RPC call
  → forwards as SessionEvent::PhaseComplete over UDS to daemon
  → per-session actor's compact FSM transitions Idle → PhaseCompleteSignaled
  → FSM schedules injection on next UserPromptSubmit hook
  → MCP server returns success to Claude
```

**Prompt injection path (the critical trick):**
```
User types next message in CC
  → CC fires UserPromptSubmit hook
  → vibe-hook binary invoked by CC, reads stdin JSON
  → vibe-hook connects to daemon UDS, sends HookReceived{UserPromptSubmit, session_id}
  → daemon looks up actor, FSM in SummaryInjected state returns pre-baked context
  → vibe-hook prints { "hookSpecificOutput": { "hookEventName": "UserPromptSubmit",
      "additionalContext": "<plan-mode summary request>" } } on stdout, exits 0
  → CC merges additionalContext into Claude's next turn
  → Claude responds with summary
  → Stop hook fires → daemon parses summary from transcript → FSM advances
```

**PreCompact ritual path:**
```
Daemon's compact FSM reaches CompactTemplated state
  → FSM has no direct way to invoke /compact (CC owns that command)
  → Instead: on next UserPromptSubmit, inject the /compact command as additionalContext
    OR tell the user via HUD "hit / then compact — template ready in clipboard"
  → PreCompact hook fires → daemon writes snapshot to ~/.vibe-copilot/history/<sid>/compacts.jsonl
  → PostCompact hook fires → daemon FSM returns to Idle
```

> **Important nuance discovered:** Hooks cannot directly execute slash commands in CC; they can only return `additionalContext` that Claude reads. The compact orchestrator therefore needs a two-step: (a) inject a natural-language instruction asking Claude to summarize & run /compact with the template, or (b) require the `vibe-phase` skill to do it. Document this as a known constraint.

## Patterns to Follow

### Pattern 1: Sidecar-spawned daemon over stdout JSONL

**What:** Tauri app bundles the daemon binary via `externalBin`, spawns it on startup using `tauri_plugin_shell::ShellExt`, and consumes its `stdout` as a JSONL event stream. The daemon's *internal* IPC with CC uses a Unix domain socket; the *Tauri ↔ daemon* channel is the sidecar's stdin/stdout.

**When:** Default path. Avoids the dual-process discovery problem (HUD doesn't need to find the daemon; Tauri owns its lifecycle).

**Why:**
- Tauri v2 `CommandEvent::Stdout` yields lines directly — natural for per-event emission.
- No extra port allocation, no TCP/WebSocket surface area for a local tool.
- `CommandEvent::Terminated` gives crash detection for free; Tauri can restart the sidecar.

**Example:**
```rust
// In Tauri setup
use tauri_plugin_shell::{ShellExt, process::CommandEvent};

tauri::Builder::default()
    .setup(|app| {
        let sidecar = app.shell().sidecar("vibe-daemon")?;
        let (mut rx, _child) = sidecar.spawn()?;
        let handle = app.handle().clone();
        tauri::async_runtime::spawn(async move {
            while let Some(ev) = rx.recv().await {
                if let CommandEvent::Stdout(line) = ev {
                    // Each line is a JSON snapshot from the daemon
                    let _ = handle.emit("hud://event", line);
                }
            }
        });
        Ok(())
    })
    .run(tauri::generate_context!())?;
```

**Alternative considered:** WebSocket via `tokio-tungstenite`. Rejected for v1: adds loopback TCP surface, port discovery, and ~140 ms latency per frame in older versions of tokio-tungstenite (recent releases close the gap, but stdio JSONL is simpler). Re-evaluate for v2 if the aggregate dashboard needs multi-daemon fan-in.

### Pattern 2: Actor-per-session on a single UDS (not per-session sockets)

**What:** Run one UDS listener at `~/.vibe-copilot/daemon.sock`. Every message carries `session_id`. The daemon maintains `DashMap<Uuid, mpsc::Sender<SessionEvent>>` and forwards events to the matching actor task.

**When:** Any time the daemon needs isolated mutable state per CC session.

**Why the PRD's "per-session .sock" should be reconsidered:**
- Binding `~/.vibe-copilot/sessions/<sid>.sock` at SessionStart requires the daemon to proactively create the socket *before* CC's hook fires — race condition.
- Socket cleanup on unclean termination requires stale-file detection.
- Hooks are fork/exec — short-lived by nature. They don't benefit from a persistent per-session socket.
- MCP servers are stdio children — they don't connect via socket at all.
- One socket + `session_id` field in the frame protocol achieves the same isolation with less plumbing.

**Keep the per-session directory** (`~/.vibe-copilot/sessions/<sid>/`) for state files, history, and lockfiles. Drop the per-session socket. Flag this as an architecture decision to confirm with the user before finalizing.

**Example:**
```rust
// Per-session actor
enum SessionEvent {
    Hook(HookPayload),
    Transcript(TranscriptEntry),
    McpCall(McpRequest),
    Shutdown,
}

async fn session_actor(mut rx: mpsc::Receiver<SessionEvent>, state: SessionState) {
    let mut fsm = CompactFsm::idle();
    while let Some(ev) = rx.recv().await {
        match ev {
            SessionEvent::McpCall(McpRequest::PhaseComplete { .. }) => {
                fsm = fsm.on_phase_complete(&state);
            }
            SessionEvent::Hook(h) if h.event == "UserPromptSubmit" => {
                if let Some(ctx) = fsm.pending_injection() {
                    h.reply_with_additional_context(ctx).await;
                }
            }
            // …
        }
    }
}
```

### Pattern 3: Typestate compact orchestrator FSM

**What:** Each FSM state is a distinct Rust type. Transitions consume `self` and return the next state. Invalid transitions fail at compile time.

**When:** The compact ritual has strict ordering (signal → inject → wait → parse → compact); a typestate FSM prevents "compact while still waiting for plan summary" bugs.

**States:**
- `Idle` — nothing to do
- `PhaseCompleteSignaled { at: Instant, phase: String }` — received signal, injection not yet primed
- `SummaryInjected { at: Instant, injection_id: Uuid }` — `additionalContext` returned on last hook
- `WaitingForPlan { deadline: Instant }` — 90s timer; polling transcript for matching Stop event
- `CompactTemplated { template: String }` — template ready, awaiting next opportunity to invoke /compact
- `Compacting` — PreCompact hook observed, PostCompact pending
- Back to `Idle`

**Why typestate over enum:** Compile-time rejection of illegal transitions (e.g., calling `.compact_now()` on `Idle`). Worth the boilerplate for a safety-critical flow.

**Example:**
```rust
struct Fsm<S>(S);
struct Idle;
struct PhaseCompleteSignaled { at: Instant, phase: String }
struct SummaryInjected { at: Instant, injection_id: Uuid }

impl Fsm<Idle> {
    fn on_phase_complete(self, phase: String) -> Fsm<PhaseCompleteSignaled> {
        Fsm(PhaseCompleteSignaled { at: Instant::now(), phase })
    }
}
impl Fsm<PhaseCompleteSignaled> {
    fn on_hook_injected(self, id: Uuid) -> Fsm<SummaryInjected> { /* … */ }
}
// Erased runtime wrapper for storage
enum AnyFsm { Idle(Fsm<Idle>), Signaled(Fsm<PhaseCompleteSignaled>), /* … */ }
```

### Pattern 4: JSONL tail via `notify-rs` + offset table

**What:** Watch `~/.claude/projects/` recursively. On `ModifyEvent`, open the file, seek to the last-stored byte offset for that path, parse newline-terminated JSON, update offset. Persist offsets in `~/.vibe-copilot/state/tail_offsets.json` so a daemon restart resumes cleanly.

**When:** Always. This is the only reliable way to observe what CC is actually sending to the model (hooks give you events, not token counts or assistant responses).

**Cross-platform:** `notify-rs` abstracts inotify (Linux), FSEvents/kqueue (macOS), `ReadDirectoryChangesW` (Windows). Use `notify::recommended_watcher()` and filter by `.jsonl` extension.

**Example:**
```rust
use notify::{Event, EventKind, RecursiveMode, Watcher, recommended_watcher};

let (tx, mut rx) = mpsc::unbounded_channel();
let mut watcher = recommended_watcher(move |res: Result<Event, _>| {
    if let Ok(ev) = res {
        if matches!(ev.kind, EventKind::Modify(_)) {
            for path in ev.paths {
                if path.extension() == Some(OsStr::new("jsonl")) {
                    let _ = tx.send(path);
                }
            }
        }
    }
})?;
watcher.watch(&claude_projects_dir(), RecursiveMode::Recursive)?;
```

**Debounce note:** CC writes multiple lines per modify burst. Use `notify-debouncer-mini` with ~100 ms debounce to batch.

### Pattern 5: Ring-buffered metrics with pre-aggregated buckets

**What:** For each session keep three `VecDeque<Sample>` rings:
- `tokens_1s`: last 60 samples at 1 s resolution → feeds tokens/min display and sparkline
- `tokens_60s`: last 60 samples at 1 min resolution → feeds burn-rate "5 h session" and weekly panels
- `context_pct`: last 600 samples at 500 ms resolution → smooth context-window gauge

Each sample is `{ t_ms: u64, tokens_in: u32, tokens_out: u32 }`. The actor pre-aggregates on ingest; HUD reads snapshots via broadcast.

**When:** Always. Computing tokens/min by scanning the full transcript on every tick is O(n); ring buffers make it O(1).

**Why fixed-size rings over `tsink`/full time-series DB:** Session lifetimes are measured in hours. A few hundred KB per session in memory is fine. Persist to disk only on clean shutdown or session end.

### Pattern 6: AST pruning via tree-sitter with aider-style tag extraction

**What:** When a code file appears in the transcript (via Read tool output), run it through the matching tree-sitter grammar using a `tags.scm` query to extract definitions (functions, classes, methods, types). Replace the file body with a skeleton: signatures + docstrings only. Keep a map `{ original_hash → full_content }` so a re-expansion hook (PreToolUse on Read) can restore the file if Claude asks for it again.

**When:** During the pre-compact ritual to maximize what survives compaction. Also optionally live (inject as `updatedInput` on Read PostToolUse) for aggressive context shrinking.

**Why tree-sitter over regex:** Handles nested scopes, language-agnostic with 130+ grammars, incremental (re-parse a single edit in <1 ms).

**Aider prior art:** Aider's repomap extracts tags via tree-sitter queries, builds a symbol dependency graph, and ranks files with PageRank. For vibe-copilot v1 we don't need PageRank — just per-file signature skeletons are enough to hit the 30-50 % reduction target. Defer ranking to v2.

**Example query (`tree-sitter-rust/queries/tags.scm`):**
```scheme
(function_item name: (identifier) @name) @definition.function
(struct_item name: (type_identifier) @name) @definition.struct
(impl_item type: (type_identifier) @name) @definition.impl
```

### Pattern 7: Broadcast channel for HUD fan-out with 10 Hz rate-limit

**What:** Daemon creates a single `tokio::sync::broadcast::Sender<HudEvent>`. Every component with something to show (metrics, FSM state changes, alerts) sends to it. The HUD bridge has one receiver; it coalesces events into snapshots every 100 ms and writes one JSONL line to sidecar stdout.

**When:** Always. Decouples producers (many) from the UI consumer (one) without backpressure complexity.

**Why coalesce:** Tokens/min updates could fire 100×/sec. The human eye can't perceive faster than ~10 Hz. Emitting a 60 KB snapshot 100×/sec to the webview is pure waste.

## Anti-Patterns to Avoid

### Anti-Pattern 1: Per-session Unix sockets

**What:** Binding `~/.vibe-copilot/sessions/<sid>.sock` for each CC session as the PRD draft suggests.

**Why bad:**
- Hooks are short-lived exec calls — no persistent connection to reuse
- MCP servers don't connect over sockets (they're stdio children)
- Creates race on SessionStart: who binds first, daemon or client?
- Stale-socket cleanup on crash requires pidfile dance
- No obvious benefit over `session_id` field in messages

**Instead:** Single `~/.vibe-copilot/daemon.sock`. Route by `session_id` in the frame.

### Anti-Pattern 2: HUD polls daemon for state

**What:** Tauri webview calling `invoke('get_session_state')` every 100 ms.

**Why bad:** Wastes IPC round-trips, creates synchronous coupling, breaks on daemon slowdown.

**Instead:** Event-driven push. Daemon emits on broadcast channel; bridge forwards via `app.emit`. Webview uses `listen("hud://tick", …)`.

### Anti-Pattern 3: Parsing full JSONL on every read

**What:** On each filesystem modify event, reading the entire transcript file from byte 0 and re-parsing.

**Why bad:** A long session's transcript grows to hundreds of MB. Full re-parse on every append is O(n²) over the session lifetime.

**Instead:** Offset table. Track `{ path → last_byte }`. Seek, read from offset, parse newline-terminated, update offset.

### Anti-Pattern 4: Direct `/compact` invocation from daemon

**What:** Daemon shells out to send `/compact` to CC's stdin.

**Why bad:** CC's TUI owns stdin. Writing to it externally is a race; there's no supported protocol for slash-command injection.

**Instead:** Hooks return `additionalContext` that instructs Claude ("your context is near capacity; please run `/compact` with this template: …"), *or* rely on the `vibe-phase` skill to do it. The PRD's "templated /compact" is necessarily Claude-driven, not daemon-driven. Document clearly.

### Anti-Pattern 5: Tying FSM advancement to wall-clock polls

**What:** `tokio::time::sleep(Duration::from_secs(90)); advance_fsm()`.

**Why bad:** If Claude responds in 20 s, you waste 70 s; if it takes 120 s, you advance too early.

**Instead:** FSM advances on *events* (Stop hook fires, transcript entry matches summary pattern). The 90 s is a *ceiling* via `tokio::time::timeout`, not a fixed delay.

### Anti-Pattern 6: Tauri IPC for daemon ↔ daemon-spawned-child comms

**What:** Using `app.emit` / `invoke` to communicate between the daemon and its own internal components.

**Why bad:** Tauri IPC is for webview ↔ host-process only. It's not an internal bus.

**Instead:** Tokio channels (`mpsc` for request/reply, `broadcast` for fan-out) inside the daemon. Tauri IPC only at the bridge boundary.

## Scalability Considerations

| Concern | 1 session | 5 concurrent sessions | 20 concurrent sessions (v2) |
|---------|-----------|----------------------|----------------------------|
| **Memory** | ~5 MB (rings + actor) | ~25 MB | ~100 MB (still trivial) |
| **File watchers** | 1 notify-rs recursive watch covers all | same | same (inotify has per-user limits on Linux; 8192 default handles this) |
| **UDS throughput** | hooks fire ~1–5/sec per session | ~25/sec aggregate | ~100/sec aggregate (UDS handles >100 k/sec) |
| **Tauri emit rate** | 10 Hz | aggregate to 10 Hz total (not per session) | coalesce — emit per-session subsnapshots every 100 ms |
| **JSONL tail lag** | <50 ms | <100 ms (sequential parse) | parallelize parsing per-file in rayon pool |
| **Tree-sitter parse** | parse on demand, cache by content hash | shared cache across sessions | shared LRU cache (100 MB cap) |

v1 targets single-session HUD per process (PRD-specified). Design above already supports v2 aggregate (registry is already multi-session-aware) — the only v2 work is a "dashboard" window type aggregating across the existing session actors.

## Suggested Build Order

Components have clear dependency chains. Roadmap phases should follow this order:

1. **Foundation: daemon skeleton + hook wrapper + UDS protocol**
   - Rust workspace with `vibe-daemon`, `vibe-hook`, `vibe-mcp`, `vibe-core` (shared types) crates
   - UDS server/client, frame format (length-prefixed JSON or bincode)
   - `vibe-hook` binary that CC can call from `.claude/settings.json`
   - End-to-end smoke: CC fires SessionStart → hook → UDS → daemon logs it
   - No UI yet
2. **MCP stdio server + session registry**
   - `rmcp`-based MCP server exposing stub `phase_start`, `phase_complete`, `session_state`, `request_compact` tools
   - Session registry demuxing UDS and MCP inputs by `session_id`
   - Per-session actor scaffolding (no FSM yet)
3. **JSONL tailer + metrics aggregator**
   - `notify-rs` watcher, offset table, parser
   - Ring buffers for tokens/min, context %, burn rate
   - Broadcast channel emitting snapshots
   - CLI smoke test: `vibe-daemon --dump` prints live snapshots to stdout
4. **Tauri v2 HUD shell with sidecar + menubar**
   - Tauri app bundles daemon as `externalBin`
   - `TrayIconBuilder` with basic menu
   - Consume sidecar stdout as JSONL stream, re-emit as `hud://event`
   - One static panel showing live metrics → proves the end-to-end pipe works
5. **HUD panels + alert system**
   - Three window modes (menubar dropdown, dockable sidebar, transparent overlay)
   - All panels from PRD (session usage, context, tokens/min, etc.)
   - In-window flash + configurable sound for 80/90/50 % thresholds
6. **Compact orchestrator FSM + `additionalContext` injection**
   - Typestate FSM
   - Hook-return path for injecting summary prompts and `/compact` instructions
   - Compact event logging to `~/.vibe-copilot/history/<sid>/compacts.jsonl`
   - Integration test harness that drives a mock CC session through the ritual
7. **AST-aware pruner (tree-sitter)**
   - Grammar bundles for top languages (Rust, TS, Python, Go — start with 4, not 130)
   - `tags.scm` queries, skeleton generator
   - Re-expansion cache and hook integration
   - Measure compression ratios on real sessions
8. **Phase detection heuristic fallback**
   - Regex match on `"Phase N complete"` / `"Milestone N complete"` patterns in Stop hook
   - Only fires if MCP `phase_complete` hasn't been called in the current session
9. **`vibe-phase` skill + distribution**
   - CC skill markdown + agent invocation patterns
   - GitHub Actions release pipeline: macOS arm64/x86_64 (notarized), Linux x86_64, Windows x86_64 (signed)
   - Homebrew tap, `cargo install vibe-copilot`

**Critical-path observation:** Phases 1–4 deliver a visible HUD with no compaction intelligence. That's a valuable checkpoint — the metrics alone solve half the PRD value prop and make the next phases verifiable on a real CC user's machine.

## Sources

- [Tauri v2 Sidecar](https://v2.tauri.app/develop/sidecar/) — HIGH confidence (official)
- [Tauri v2 IPC](https://v2.tauri.app/concept/inter-process-communication/) — HIGH confidence (official)
- [Tauri v2 System Tray](https://v2.tauri.app/learn/system-tray/) — HIGH confidence (official)
- [Claude Code Hooks Reference](https://code.claude.com/docs/en/hooks) — HIGH confidence (official; verified all 27 hook events and the `hookSpecificOutput.additionalContext` injection mechanism)
- [rmcp — Official Rust MCP SDK](https://github.com/modelcontextprotocol/rust-sdk) — HIGH confidence (official)
- [rmcp build guide (Shuttle)](https://www.shuttle.dev/blog/2025/07/18/how-to-build-a-stdio-mcp-server-in-rust) — MEDIUM
- [notify-rs](https://github.com/notify-rs/notify) — HIGH confidence (widely used: cargo-watch, deno, rust-analyzer, watchexec)
- [tokio UnixStream](https://docs.rs/tokio/latest/tokio/net/struct.UnixStream.html) — HIGH confidence (official)
- [tokio Unix domain socket example (axum)](https://github.com/tokio-rs/axum/blob/main/examples/unix-domain-socket/src/main.rs) — HIGH
- [Aider repomap design](https://aider.chat/2023/10/22/repomap.html) — HIGH confidence (primary source for tree-sitter tag extraction + ranking approach)
- [Aider repomap docs](https://aider.chat/docs/repomap.html) — HIGH
- [Tree-sitter](https://github.com/tree-sitter/tree-sitter) — HIGH confidence (official)
- [tree-sitter-rust grammar](https://github.com/tree-sitter/tree-sitter-rust) — HIGH
- [Typestate pattern in Rust (Embedded Rust Book)](https://docs.rust-embedded.org/book/static-guarantees/typestate-programming.html) — HIGH
- [Typestate FSM examples (Hoverbear)](https://hoverbear.org/blog/rust-state-machine-pattern/) — MEDIUM
- [Claude Code JSONL transcript location & format](https://fazm.ai/blog/claude-code-previous-sessions-jsonl-transcripts) — MEDIUM (community documentation; confirmed file path `~/.claude/projects/<proj>/<sid>.jsonl` in multiple sources)
- [IPC performance comparison (Baeldung)](https://www.baeldung.com/linux/ipc-performance-comparison) — MEDIUM
- [Tauri sidecar monitor pattern (reachy-mini)](https://deepwiki.com/pollen-robotics/reachy-mini-desktop-app/3.2-daemon-management) — LOW-MEDIUM (illustrative real-world example)

## Confidence Notes

- **HIGH confidence:** Hook event names, hook JSON schemas, MCP Rust SDK usage, notify-rs cross-platform behavior, Tauri v2 sidecar mechanics, tree-sitter integration. All verified against official sources.
- **MEDIUM confidence:** Precise JSONL schema Claude Code writes (community-documented, structure confirmed across 3+ sources, but no official Anthropic schema doc found). Re-verify by parsing a live session before building the tailer.
- **MEDIUM-LOW confidence:** "Per-session UDS is bad" is my recommendation from first-principles, not found in any existing vibe-copilot-like project. Flag for explicit user sign-off; could be wrong if there's a reason in the PRD I'm missing.
- **OPEN QUESTION:** Whether CC hooks can return an instruction that causes Claude to *actually execute* `/compact` (vs. the user having to type it). The injection-via-additionalContext path is documented, but a slash command typed by Claude might just be rendered as text, not interpreted. Needs a live test. If blocked, the fallback is "HUD tells user it's time" — still useful but less autonomous than the PRD implies.
