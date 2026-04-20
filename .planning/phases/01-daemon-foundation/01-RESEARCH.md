# Phase 1: Daemon Foundation - Research

**Researched:** 2026-04-19
**Domain:** Rust async daemon, CC hook integration, per-session state, metrics aggregation
**Confidence:** HIGH

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| DAEM-01 | Bind UDS at `~/.vibe-copilot/daemon.sock` (single socket, session-ID routing) | Verified: `interprocess 2.4.2` + `tokio` feature on Unix; named pipe fallback on Windows; single-socket routing pattern confirmed in ARCHITECTURE.md Pattern 2 |
| DAEM-02 | Parse SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PreCompact hook payloads | Verified: all five hook schemas pulled from code.claude.com/docs/en/hooks; universal fields (`session_id`, `transcript_path`, `cwd`, `permission_mode`, `hook_event_name`) plus event-specific fields documented |
| DAEM-03 | Per-session state keyed by `session_id` (from SessionStart) | Verified: SessionStart payload carries `session_id`; `DashMap<Uuid, mpsc::Sender<SessionEvent>>` actor-registry pattern in ARCHITECTURE.md |
| DAEM-05 | Tail CC JSONL transcript, aggregate token counts per turn | Verified against live session: `~/.claude/projects/<proj-slug>/<session_id>.jsonl`; assistant turns contain `message.usage.{input_tokens, output_tokens, cache_creation_input_tokens, cache_read_input_tokens}` plus `message.model`; `notify 6.1+` + offset-table pattern |
| DAEM-06 | Daemon persistent across CC sessions; CC sessions attach via hooks without restart | Verified: daemon is a long-running process with single listener; hooks are short-lived exec that connect per-event — no restart coupling |
| METR-01 | Session usage % via CC `/status` polling, cross-checked vs hook token counts | Verified: statusline stdin JSON includes `rate_limits.five_hour.{used_percentage, resets_at}` (Max/Pro only); cumulative tokens via `context_window.total_input_tokens`/`total_output_tokens`; note: `rate_limits` absent on API-mode users |
| METR-02 | Weekly rate-limit % from `/status` JSON | Verified: `rate_limits.seven_day.{used_percentage, resets_at}` in statusline payload (Max/Pro only) |
| METR-03 | Context window % = JSONL turn-token sums vs model max | Verified: statusline provides pre-computed `context_window.used_percentage` AND `context_window.current_usage.{input_tokens, output_tokens, cache_creation_input_tokens, cache_read_input_tokens}`; per-turn granularity requires JSONL tailing (statusline re-runs only after assistant messages, so it lags) |
| METR-04 | Rolling 60s tokens/min from hook events (sparkline) | Verified: hook events fire per tool call; JSONL assistant entries carry per-turn `usage` object; use `VecDeque<Sample>` ring buffer per ARCHITECTURE.md Pattern 5 |
| METR-06 | Active skill/agent name and elapsed time from PreToolUse | Verified: PreToolUse payload includes `tool_name`, `tool_input`, `tool_use_id`; subagent context adds optional `agent_id`, `agent_type`; skill tracking derived from MCP tool name prefix `mcp__<server>__*` |
| METR-07 | MCP tool in-flight via PreToolUse → PostToolUse delta | Verified: `tool_use_id` is the correlation key; `active_tool_calls = count(PreToolUse) - count(PostToolUse)`; ARCHITECTURE.md warns hooks are best-effort (anthropics/claude-code#6305) — must self-heal from JSONL ground truth |
</phase_requirements>

<user_constraints>
## User Constraints

No CONTEXT.md exists for this phase (research spawned from `/gsd:plan-phase 1`). Constraints are inherited from project-level decisions in STATE.md:

### Locked Decisions (from STATE.md Accumulated Context)

- **Architecture:** MCP + hooks hybrid (Phase 2+ adds MCP; Phase 1 is hooks + JSONL only)
- **Stack:** Rust daemon + Tauri v2 HUD — Phase 1 is daemon-only, no Tauri
- **Phase 1 IPC:** Use `interprocess 2.4.2` from day one for Windows compatibility; UDS is macOS/Linux-only. **This is a hard constraint** — writing code against `tokio::net::UnixListener` directly is explicitly forbidden.
- **Single UDS at `~/.vibe-copilot/daemon.sock` with session_id routing** — PRD's per-session socket draft was superseded by ARCHITECTURE.md Pattern 2 (confirmed in SUMMARY.md as needing user sign-off; research recommendation stands).
- **Workspace layout:** Flat `crates/` with virtual root manifest per STACK.md.

### Claude's Discretion (research recommendations)

- Wire format on the UDS (length-prefixed JSON via `tokio_util::codec::LengthDelimitedCodec` recommended — see Pattern 4 below)
- Offset-table persistence format for JSONL tailer (`~/.vibe-copilot/state/tail_offsets.json` recommended)
- Internal channel topology (`mpsc` for per-session actor, `broadcast` for HUD fan-out — both standard per Pattern 7)
- Ring-buffer sizes and sampling resolution (Pattern 5 suggests 1s/60s/500ms)
- `--dump` CLI output format (TBD; recommend JSON-per-tick for composability)

### Deferred Ideas (OUT OF SCOPE for Phase 1)

- MCP stdio server (Phase 2 — DAEM-04, METR-08)
- HUD (Phase 3 — all HUD-*, ALRT-* requirements)
- Compact orchestrator (Phase 4 — COMP-*, DAEM-07)
- AST pruning (Phase 5 — AST-*)
- Distribution/signing (Phase 6 — DIST-*)
- `$ cost` tracking (Phase 3 — METR-05)
- Multi-session aggregate dashboard (v2)
</user_constraints>

## Summary

Phase 1 delivers a standalone Rust daemon that observes every Claude Code session passively and exposes the observations via a CLI `--dump` command. It is the plumbing layer; nothing downstream works without it. Every later phase (MCP server, HUD, compact orchestrator, AST pruner) consumes Phase 1's session registry, ring-buffer metrics, and hook ingress. Because of this leverage, getting the IPC transport choice, the hook payload schema, and the JSONL offset-table pattern right in Phase 1 prevents rework in five later phases.

The happy path is straightforward: `tokio` runtime, `interprocess 2.4.2` (tokio feature) listening on `~/.vibe-copilot/daemon.sock`, a tiny `vibe-hook` wrapper binary registered in `~/.claude/settings.json` that forwards hook JSON to the daemon over that socket, `notify` watching `~/.claude/projects/` recursively, per-session actor tasks holding `VecDeque<Sample>` ring buffers, and a `clap`-driven CLI for `--dump`. All pieces are off-the-shelf crates with verified APIs.

The highest-leverage risks are non-obvious and should be designed against from day one: (1) **Windows IPC irreversibility** — any code written against `tokio::net::UnixListener` directly is dead on Windows and must be rewritten; `interprocess` is not optional. (2) **Session-ID correlation across three streams** (hooks, MCP later, JSONL now) — `SessionStart.session_id` must be treated as the single source of truth; drift silently corrupts every metric. (3) **JSONL schema is undocumented** — Anthropic does not publish it; the parser must treat every line as potentially unknown and log-and-skip, never crash. (4) **`active_tool_calls` must self-heal from JSONL** because hooks are best-effort (anthropics/claude-code#6305).

**Primary recommendation:** Build Phase 1 in 4 waves: (a) workspace + `vibe-core`/`vibe-ipc` shared types + `vibe-hook` stub; (b) UDS ingress via `interprocess` + session registry + actor scaffolding; (c) JSONL tailer with offset table + ring-buffer metrics; (d) `--dump` CLI + integration tests. Wire Windows CI from Wave 1 — not Wave 4.

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `tokio` | `1.40+` | Async runtime | Required by `interprocess(tokio)`, `notify`, `axum`, `linemux`. Use `features = ["full"]` in `vibe-daemon` binary; narrower features in libs |
| `tokio-util` | `0.7+` | `LengthDelimitedCodec`, `CancellationToken`, `JoinSet` | Codec for framed UDS protocol; cancellation for graceful shutdown |
| `interprocess` | `2.4.2` | Cross-platform local sockets (UDS on Unix, named pipes on Windows) | **Mandatory** per STATE.md. Enable `features = ["tokio"]`. Raw `tokio::net::UnixListener` is explicitly forbidden |
| `notify` | `6.1+` | Cross-platform FS events (inotify/FSEvents/ReadDirectoryChangesW) | Used by cargo-watch, Deno, rust-analyzer. Pair with `notify-debouncer-mini` for ~100ms debounce |
| `serde` | `1.0+` | Derive-based (de)serialization | Universal; `features = ["derive"]` |
| `serde_json` | `1.0+` | JSON for hook payloads + JSONL lines | Faster than `simd-json` on small objects (CC lines are <8KB typical) |
| `uuid` | `1.x` | Session IDs (CC uses UUIDs) | `features = ["v4", "serde"]` |
| `dashmap` | `5.x` / `6.x` | Concurrent `session_id → actor handle` map | Per ARCHITECTURE.md Pattern 2 — no `Arc<Mutex<HashMap>>` across awaits |
| `clap` | `4.5+` | CLI argument parsing | Derive API; required for `vibe-copilot daemon`, `--dump <session_id>`, `vibe-copilot status` |
| `tracing` | `0.1` | Structured logging facade | Span-aware; pairs with `tracing-subscriber` |
| `tracing-subscriber` | `0.3+` | Log formatter with stderr-only output | **Stderr-only** (anticipating Phase 2 MCP server where stdout is protocol) |
| `tracing-appender` | `0.2+` | Non-blocking file logger | Write to `~/.vibe-copilot/logs/daemon.log` with daily rotation |
| `thiserror` | `1.0+` | Typed errors in libs (`vibe-core`, `vibe-ipc`) | Standard Rust lib pattern |
| `anyhow` | `1.0+` | Ergonomic errors in binary top-level | Only in `main.rs` and orchestration |
| `directories` | `5.0+` | Platform-native config paths | `~/.vibe-copilot/` on Unix, `%APPDATA%\vibe-copilot\` on Windows |
| `toml` | `0.8+` | Config file parsing | `~/.vibe-copilot/config.toml` |
| `chrono` | `0.4+` | Timestamps | `features = ["serde"]`; CC transcripts use ISO-8601 strings |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `notify-debouncer-mini` | `0.4+` | Debounce rapid FS events | JSONL tailer — CC writes multiple lines per modify burst; debounce ~100ms |
| `linemux` | `0.3+` | Async multiplexed line-buffered tailing over `notify` | **Optional.** STACK.md lists as MEDIUM-HIGH confidence. Consider only if the hand-rolled `notify` + `tokio::fs::File::seek`/read pattern gets messy. Fall back to rolling our own thin wrapper (~200 lines) if blocker encountered |
| `tokio-stream` | `0.1+` | Stream combinators for channels | If converting `mpsc::Receiver` to `Stream` for composition |
| `futures` | `0.3+` | Stream/sink combinators | Companion to `tokio-util` codecs |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `interprocess` | `tokio::net::UnixListener` | **Rejected.** Not stable on Windows; forces two code paths. Explicitly forbidden by STATE.md |
| `interprocess` | `parity-tokio-ipc` | **Rejected.** Less maintained; older tokio support |
| `interprocess` | gRPC via `tonic` | **Rejected.** Overkill for local IPC; binary bloat |
| `interprocess` | WebSocket over 127.0.0.1 TCP | **Rejected.** Triggers firewall prompts on macOS/Windows; needs port management |
| `notify` | Raw inotify / FSEvents / ReadDirectoryChangesW | **Rejected.** Not cross-platform |
| `notify` | Polling with `tokio::time::interval` | **Rejected.** Wastes CPU; misses events between polls |
| `serde_json` | `simd-json` | **Rejected.** Only wins on large docs; 1.6x slower on <8KB objects per AnnikaCodes benchmarks |
| Framed UDS (length-prefixed JSON) | JSON-RPC 2.0 | **Use JSON-RPC only for Phase 2 MCP surface.** Phase 1 UDS is a private bus — length-prefixed JSON is simpler |
| Framed UDS | Raw newline-delimited JSON | **Acceptable alternative** for simpler debugging; downside is no partial-read protection on slow clients |
| `chrono` | `jiff` | `jiff` nicer API; `chrono` has wider ecosystem. Defer — not blocking |
| `dashmap` | `tokio::sync::RwLock<HashMap>` | Acceptable but `dashmap` is sharded and has zero-await locks |

**Installation (new Cargo workspace):**
```toml
# Cargo.toml (workspace root — no [package])
[workspace]
resolver = "2"
members = ["crates/*"]

[workspace.dependencies]
tokio = { version = "1", features = ["full"] }
tokio-util = { version = "0.7", features = ["codec"] }
interprocess = { version = "2.4.2", features = ["tokio"] }
notify = "6.1"
notify-debouncer-mini = "0.4"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
uuid = { version = "1", features = ["v4", "serde"] }
dashmap = "6"
clap = { version = "4.5", features = ["derive"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "fmt"] }
tracing-appender = "0.2"
thiserror = "1"
anyhow = "1"
directories = "5"
toml = "0.8"
chrono = { version = "0.4", features = ["serde"] }
```

## Architecture Patterns

### Recommended Project Structure

```
vibe-copilot/
├── Cargo.toml                 # Virtual workspace manifest (no [package])
├── Cargo.lock
├── crates/
│   ├── vibe-core/             # Shared types: SessionState, SessionEvent, Metrics (lib)
│   ├── vibe-ipc/              # UDS wire protocol: Request/Response/Event enums (lib)
│   ├── vibe-hook/             # Hook wrapper binary — CC exec's this per hook (bin)
│   ├── vibe-daemon/           # Daemon binary — ingress + registry + tailer + metrics (bin)
│   └── vibe-cli/              # `vibe-copilot` CLI: daemon start/status/--dump (bin)
├── .github/
│   └── workflows/
│       └── ci.yml             # macOS + Linux + Windows matrix from Wave 1
└── README.md
```

**Rationale:**
- `vibe-ipc` is a shared crate so protocol changes are compile-time-checked between `vibe-hook` (client) and `vibe-daemon` (server). Same pattern will extend to Tauri in Phase 3.
- `vibe-hook` is its own binary crate so it compiles to a tiny standalone executable CC can exec quickly (sub-200ms per Pitfall 1 below).
- `vibe-cli` separate from `vibe-daemon` so future `cargo install vibe-copilot` can ship only the CLI+daemon without the Tauri tree (Phase 6 concern but layout today).
- Omit `vibe-mcp`, `vibe-ast`, `vibe-hooks` (axum) crates for Phase 1 — add in later phases. Start thin.

### Pattern 1: Hook wrapper → UDS ingress (core ingest path)

**What:** `vibe-hook` is a minimal binary that CC exec's on every hook event. It reads JSON from stdin, opens a connection to `~/.vibe-copilot/daemon.sock`, sends `{ session_id, event: <parsed payload> }` as a length-prefixed frame, optionally reads a response (for `additionalContext` injection — deferred to Phase 4), prints any response JSON to stdout, and exits 0.

**When:** Every hook event. This is the sole ingress path for event data in Phase 1.

**Why:** Hooks are short-lived exec calls. The wrapper must exit within CC's timeout (default 600s for command hooks, but we target <200ms to keep the tool loop snappy). Connecting to a long-running daemon over UDS is the cleanest way to hand off the payload without blocking CC's critical path.

**Example (vibe-hook main):**
```rust
// Source: STACK.md §Rust Daemon — IPC; ARCHITECTURE.md §Pattern 2
use interprocess::local_socket::{
    prelude::*, GenericFilePath, GenericNamespaced, ListenerOptions,
    tokio::{prelude::*, Stream},
    ToFsName, ToNsName,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_util::codec::{Framed, LengthDelimitedCodec};

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    // 1. Slurp stdin (hook JSON payload from CC)
    let mut input = String::new();
    tokio::io::stdin().read_to_string(&mut input).await?;
    let payload: serde_json::Value = serde_json::from_str(&input)?;

    // 2. Connect to daemon UDS (or named pipe on Windows)
    let name = socket_path()?;
    let stream = Stream::connect(name).await?;
    let mut framed = Framed::new(stream, LengthDelimitedCodec::new());

    // 3. Send length-prefixed JSON frame
    let frame = serde_json::to_vec(&payload)?;
    framed.send(frame.into()).await?;

    // 4. Read optional response (e.g., additionalContext) — Phase 4 feature
    //    Phase 1: no response needed, just exit 0
    Ok(())
}

fn socket_path() -> anyhow::Result<interprocess::local_socket::Name<'static>> {
    let home = directories::UserDirs::new()
        .ok_or_else(|| anyhow::anyhow!("no home dir"))?;
    let path = home.home_dir().join(".vibe-copilot/daemon.sock");
    // On Windows, interprocess will convert to namespaced pipe
    Ok(path.to_fs_name::<GenericFilePath>()?.into_owned())
}
```

**Failure modes to handle gracefully:**
- Daemon not running → `vibe-hook` must still exit 0 (never break CC). Log to stderr (goes to CC debug log) and exit.
- Socket missing → same: exit 0 silently.
- Timeout on send → use `tokio::time::timeout(Duration::from_millis(150), …)`; exit 0 on expiry.

### Pattern 2: Single UDS + session_id routing (daemon ingress)

**What:** One `UnixListener` (via `interprocess::local_socket::tokio::Listener`) at `~/.vibe-copilot/daemon.sock`. Every incoming frame is a JSON object with a `session_id` field. The daemon routes to a per-session actor via `DashMap<Uuid, mpsc::Sender<SessionEvent>>`.

**When:** Always. Do not implement per-session sockets (see Anti-Pattern 1).

**Example (daemon ingress loop):**
```rust
// Source: ARCHITECTURE.md §Pattern 2; interprocess 2.4.2 docs
use interprocess::local_socket::{
    prelude::*, GenericFilePath, ListenerOptions, ToFsName,
    tokio::prelude::*,
};
use tokio::sync::mpsc;
use dashmap::DashMap;
use std::sync::Arc;
use uuid::Uuid;

type Registry = Arc<DashMap<Uuid, mpsc::Sender<SessionEvent>>>;

pub async fn run_ingress(
    registry: Registry,
    tx_new_session: mpsc::Sender<Uuid>,
) -> anyhow::Result<()> {
    let path = socket_path()?;
    // Unlink stale socket first (macOS/Linux) — interprocess handles Windows
    let _ = std::fs::remove_file(&runtime_path()?);
    let listener = ListenerOptions::new().name(path).create_tokio()?;

    loop {
        let conn = listener.accept().await?;
        let registry = registry.clone();
        let tx_new = tx_new_session.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_conn(conn, registry, tx_new).await {
                tracing::warn!(error = %e, "ingress connection failed");
            }
        });
    }
}

async fn handle_conn(
    conn: Stream,
    registry: Registry,
    tx_new: mpsc::Sender<Uuid>,
) -> anyhow::Result<()> {
    let mut framed = Framed::new(conn, LengthDelimitedCodec::new());
    while let Some(frame) = framed.next().await.transpose()? {
        let payload: HookFrame = serde_json::from_slice(&frame)?;
        let sid = payload.session_id;
        let sender = match registry.get(&sid) {
            Some(s) => s.clone(),
            None => {
                // First time seeing this session → spawn actor
                let (tx, rx) = mpsc::channel(256);
                registry.insert(sid, tx.clone());
                tx_new.send(sid).await.ok();
                tokio::spawn(session_actor(sid, rx));
                tx
            }
        };
        sender.send(SessionEvent::Hook(payload)).await?;
    }
    Ok(())
}
```

### Pattern 3: Per-session actor task

**What:** One `tokio::spawn`ed task per CC session, fed by a bounded `mpsc::Receiver<SessionEvent>`. The actor owns all mutable state for that session (ring buffers, `active_tool_calls` counter, current phase, current tool, etc.) and serializes all mutations — no locks needed inside.

**When:** Always. This is the daemon's core concurrency model.

**Example:**
```rust
// Source: ARCHITECTURE.md §Pattern 2; STACK.md Anti-Recommendation 4
pub enum SessionEvent {
    Hook(HookFrame),
    Transcript(TranscriptEntry),
    StatusPoll(StatusPayload),  // METR-01/02 /status poller
    DumpRequest(oneshot::Sender<SessionSnapshot>),
    Shutdown,
}

pub struct SessionState {
    pub session_id: Uuid,
    pub transcript_path: PathBuf,
    pub active_tool_calls: i32,
    pub active_tool: Option<ActiveTool>,     // METR-06/07
    pub current_agent: Option<String>,       // METR-06 (subagent tracking)
    pub tokens_1s: VecDeque<TokenSample>,    // METR-04 (60 samples @ 1s)
    pub tokens_60s: VecDeque<TokenSample>,   // burn rate for longer windows
    pub context_pct: f32,                    // METR-03
    pub rate_limits: Option<RateLimits>,     // METR-01/02 (from /status poll)
    pub model: Option<String>,               // for context_window_size lookup
}

async fn session_actor(sid: Uuid, mut rx: mpsc::Receiver<SessionEvent>) {
    let mut state = SessionState::new(sid);
    while let Some(ev) = rx.recv().await {
        match ev {
            SessionEvent::Hook(h) => handle_hook(&mut state, h),
            SessionEvent::Transcript(t) => update_metrics(&mut state, t),
            SessionEvent::StatusPoll(s) => apply_status(&mut state, s),
            SessionEvent::DumpRequest(reply) => {
                let _ = reply.send(state.snapshot());
            }
            SessionEvent::Shutdown => break,
        }
    }
}
```

### Pattern 4: JSONL tail via `notify` + offset table

**What:** Watch `~/.claude/projects/` recursively with `notify`. On `ModifyEvent` for any `*.jsonl`, open the file, seek to the last-stored byte offset for that path, read to EOF, parse newline-terminated JSON lines, update offset. Persist offsets in `~/.vibe-copilot/state/tail_offsets.json` for restart recovery.

**When:** Always. This is the only ground-truth source for token counts and assistant responses — hooks don't carry those.

**Verified transcript location:** Live session on this machine lives at `~/.claude/projects/-Users-hanksha-Code-vibe-copilot/<session_id>.jsonl`. Directory naming replaces `/` with `-` and prepends `-`. Subagent transcripts live under `<session_id>/subagents/agent-<id>.jsonl`.

**Verified JSONL entry types** (live session parse): `user`, `assistant`, `system`, `attachment`, `file-history-snapshot`, `last-prompt`, `permission-mode`, `queue-operation`, `custom-title`. Parser must accept all and log-and-skip unknown. Only `user` and `assistant` carry tokens-of-interest.

**Verified assistant turn fields** (live session):
```jsonc
{
  "parentUuid": "...",
  "isSidechain": false,
  "type": "assistant",
  "uuid": "...",
  "timestamp": "2026-04-19T20:09:36.739Z",  // ISO-8601 UTC
  "message": {
    "id": "msg_...",
    "container": null,
    "model": "claude-sonnet-4-6",            // METR-03: used for context_window_size lookup
    "role": "assistant",
    "stop_reason": "end_turn",
    "stop_sequence": null,
    "type": "message",
    "usage": {                                // CRITICAL: METR-03, METR-04 source
      "input_tokens": 1,
      "output_tokens": 102,
      "cache_creation_input_tokens": 1195,
      "cache_read_input_tokens": 82042,
      "server_tool_use": {
        "web_search_requests": 0,
        "web_fetch_requests": 0
      },
      "service_tier": "standard",
      "cache_creation": {
        "ephemeral_1h_input_tokens": 1195,
        "ephemeral_5m_input_tokens": 0
      },
      "inference_geo": "",
      "iterations": [...],                    // optional; per-iteration breakdown
      "speed": "standard"
    },
    "content": [...]
  },
  "error": null,
  "isApiErrorMessage": false,
  "apiErrorStatus": null,
  "userType": "external",
  "entrypoint": "cli",
  "cwd": "/Users/hanksha/Code/vibe_copilot",
  "sessionId": "52f1d667-56c2-4ef0-bc8d-bcc628e4b6be",
  "version": "2.1.114",
  "gitBranch": "HEAD"
}
```

Context-window-used calculation (per CC statusline docs, verified): `input_tokens + cache_creation_input_tokens + cache_read_input_tokens` (input-only; excludes `output_tokens`). Store this per-turn and divide by `context_window_size` for METR-03.

**Synthetic turn gotcha:** First assistant entry sometimes has `"model": "<synthetic>"` with all-zero usage. Filter out `model == "<synthetic>"` before aggregating.

**Example (offset-tracking tailer):**
```rust
// Source: ARCHITECTURE.md §Pattern 4; notify docs
use notify::{RecursiveMode, Watcher, recommended_watcher, Event, EventKind};
use std::collections::HashMap;
use std::path::PathBuf;
use tokio::fs::File;
use tokio::io::{AsyncSeekExt, AsyncBufReadExt, BufReader, SeekFrom};

pub struct JsonlTailer {
    offsets: HashMap<PathBuf, u64>,
    offsets_path: PathBuf,
}

impl JsonlTailer {
    pub async fn on_modified(
        &mut self,
        path: PathBuf,
        tx: &mpsc::Sender<(Uuid, TranscriptEntry)>,
    ) -> anyhow::Result<()> {
        let offset = self.offsets.get(&path).copied().unwrap_or(0);
        let mut f = File::open(&path).await?;
        let size = f.metadata().await?.len();
        if size < offset {
            // File truncated/rotated; start over
            self.offsets.insert(path.clone(), 0);
            return Ok(());
        }
        f.seek(SeekFrom::Start(offset)).await?;
        let mut reader = BufReader::new(f);
        let mut line = String::new();
        let mut new_offset = offset;
        while reader.read_line(&mut line).await? > 0 {
            new_offset += line.len() as u64;
            if let Ok(entry) = serde_json::from_str::<TranscriptEntry>(&line) {
                if let Some(sid) = entry.session_id() {
                    let _ = tx.send((sid, entry)).await;
                }
            } // unknown line types are log-and-skip
            line.clear();
        }
        self.offsets.insert(path, new_offset);
        self.persist().await?;
        Ok(())
    }
}

pub fn spawn_watcher(tx: mpsc::UnboundedSender<PathBuf>) -> anyhow::Result<RecommendedWatcher> {
    let mut watcher = recommended_watcher(move |res: notify::Result<Event>| {
        if let Ok(ev) = res {
            if matches!(ev.kind, EventKind::Modify(_) | EventKind::Create(_)) {
                for path in ev.paths {
                    if path.extension().and_then(|s| s.to_str()) == Some("jsonl") {
                        let _ = tx.send(path);
                    }
                }
            }
        }
    })?;
    let dir = claude_projects_dir()?;
    watcher.watch(&dir, RecursiveMode::Recursive)?;
    Ok(watcher)
}

fn claude_projects_dir() -> anyhow::Result<PathBuf> {
    Ok(directories::UserDirs::new()
        .ok_or_else(|| anyhow::anyhow!("no home"))?
        .home_dir()
        .join(".claude/projects"))
}
```

**Debounce:** Use `notify-debouncer-mini` with a 100ms window; CC writes multiple lines per burst and the raw `ModifyEvent` stream will fire 5-10× per turn.

### Pattern 5: Ring-buffered metrics (O(1) HUD reads)

**What:** Per session, keep `VecDeque<TokenSample>` rings:
- `tokens_1s`: last 60 samples at 1s resolution → METR-04 tokens/min, sparkline
- `tokens_60s`: last 60 samples at 1min resolution → burn-rate and 5-hour projections (v1.1)

Each `TokenSample { t_ms: u64, input: u32, output: u32, cache_create: u32, cache_read: u32 }`. Insert on every `TranscriptEntry(assistant turn)`.

**When:** Always. Computing tokens/min by scanning the transcript on every HUD read is O(n) per tick.

**tokens/min calculation:** Sum last-60s window of `output_tokens` (what user actually paid for). Display as "tok/min" = (sum_60s_output * 60 / elapsed_window_seconds).

### Pattern 6: /status polling via statusline sidecar (METR-01/02)

**What:** METR-01/METR-02 require session-usage % and weekly rate-limit % from CC's internal status state. Verified: this data is **not in hook payloads** and **not in JSONL transcripts**. The only documented source is CC's statusline stdin JSON, which fires on every assistant message + every 300ms debounce window.

**Implementation approach (recommended):**
1. Register a statusline script (`vibe-copilot status-bridge`) in `~/.claude/settings.json` under `statusLine.command`.
2. The script reads statusline JSON from stdin, POSTs it to `~/.vibe-copilot/daemon.sock` as a `StatusPoll` event, then prints a minimal status line to stdout (the user's existing statusline).
3. Daemon absorbs `rate_limits.five_hour.used_percentage`, `rate_limits.seven_day.used_percentage`, `context_window.*` into session state.

**Alternative considered and rejected:** A background thread in the daemon that calls `claude --print /status --output-format json` on a 30s timer (per METR-01 text). This spawns a subprocess per poll, competes with the user's shell for CC slots, and is noticeably slower. The statusline piggyback is zero-cost.

**Important absence case:** `rate_limits` is **only populated for Claude Max/Pro subscribers** (per statusline docs, verified). API-mode users (`api_mode=true` in vibe-copilot config, Phase 3) will never see `rate_limits.*`. Daemon must handle absence: treat as `None`, surface "N/A" in dump. This directly affects METR-01/METR-02 — document as a known limitation, not a bug.

### Pattern 7: CLI `--dump <session_id>` output format

**What:** `vibe-copilot --dump <session_id>` prints a live JSON snapshot of the session state to stdout, updating every N ms. This is the Phase 1 end-to-end verification tool (no HUD yet) and doubles as an integration-test oracle.

**Recommended format:** One JSON object per line (JSONL on stdout), emitting every 100ms. Fields mirror ARCHITECTURE.md Pattern 5 plus the metrics:

```json
{
  "session_id": "52f1d667-...",
  "t_ms": 1713563412345,
  "model": "claude-sonnet-4-6",
  "transcript_path": "/Users/hanksha/.claude/projects/.../52f1d667-....jsonl",
  "metrics": {
    "session_usage_pct": 23.5,          // METR-01 (from statusline; null if absent)
    "weekly_rate_limit_pct": 41.2,      // METR-02 (from statusline; null if absent)
    "context_window_pct": 8.0,          // METR-03 (from JSONL or statusline)
    "context_window_size": 200000,
    "tokens_per_min": 142,              // METR-04 (rolling 60s output tokens × 60)
    "active_tool": { "name": "Bash", "started_at_ms": 1713563410000 },  // METR-07
    "active_agent": null,               // METR-06 (subagent_type from agent_type field)
    "active_tool_calls": 1
  },
  "counters": {
    "hooks_received": 142,
    "transcript_entries_parsed": 287
  }
}
```

**Implementation:** `clap` `--dump` subcommand connects to daemon UDS, sends `{"op":"subscribe_dump","session_id":"..."}`, reads snapshots as they arrive.

### Anti-Patterns to Avoid

- **Per-session UDS sockets.** Already documented in ARCHITECTURE.md Anti-Pattern 1. Single socket + `session_id` routing.
- **`tokio::net::UnixListener` directly.** Breaks Windows. Use `interprocess`.
- **`println!` / `dbg!` anywhere in the daemon or `vibe-hook`.** Even in Phase 1 where we have no MCP server yet, establish the discipline now — Phase 2 adds MCP and a single print will silently corrupt JSON-RPC. Enforce with `#![deny(clippy::print_stdout, clippy::print_stderr)]` on `vibe-daemon` and `vibe-mcp` (later); use `tracing` exclusively.
- **Parsing full JSONL on every read.** Offset table is mandatory — a long CC session is hundreds of MB.
- **`Arc<Mutex<HashMap<Uuid, SessionState>>>` held across awaits.** Use `DashMap<Uuid, mpsc::Sender<SessionEvent>>` and let the actor own state.
- **`tokio::spawn` without `JoinSet` for dynamic session tasks.** Tasks leak on shutdown. Use `JoinSet` + `CancellationToken`.
- **Trusting `active_tool_calls` from hook counts alone.** Hooks are best-effort; cross-check against the JSONL ground truth on every assistant turn.
- **Crashing on unknown JSONL line types.** CC ships new transcript entry types without warning. Parser must log-and-skip.
- **Making `vibe-hook` block on daemon responses in Phase 1.** No `additionalContext` injection until Phase 4. Fire-and-forget the hook frame.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Cross-platform local IPC | Wrap `std::os::unix::net` + `std::os::windows::net::named_pipe` manually | `interprocess 2.4.2` with `tokio` feature | Two code paths is where bugs live. `interprocess` abstracts. STATE.md mandates this. |
| Cross-platform FS watching | Call inotify/FSEvents/ReadDirectoryChangesW yourself | `notify 6.1+` | Used by cargo-watch, Deno, rust-analyzer. You won't outperform them. |
| Debouncing FS events | `tokio::time::sleep` loop | `notify-debouncer-mini` | Mini handles coalescing, path dedup, rotation correctly |
| Frame-delimited binary protocol | Roll length prefixing yourself | `tokio_util::codec::LengthDelimitedCodec` | Partial-read safety, framing bugs are subtle |
| JSON parsing | `nom`/hand-written | `serde_json` | Standard; fast enough (<8KB lines); `simd-json` actually slower at this size |
| Structured logging | `println!` or `env_logger` | `tracing` + `tracing-subscriber` | Span-aware; already the ecosystem standard; required for Phase 2 stdout-protocol cleanliness |
| Platform-native config paths | Hardcode `~/.vibe-copilot/` | `directories 5.0+` | Windows `%APPDATA%` mapping, XDG compliance |
| Concurrent map | `Arc<Mutex<HashMap>>` or `Arc<RwLock<HashMap>>` | `dashmap 6.x` | Sharded internally; zero await holds |
| Per-task handle tracking | `Vec<JoinHandle>` | `tokio::task::JoinSet` | Prevents task leaks on shutdown |
| Graceful shutdown | Global `AtomicBool` | `tokio_util::sync::CancellationToken` | Composable, structured |
| CC `/status` polling | Subprocess `claude --print /status` on 30s timer | Register `vibe-copilot status-bridge` as CC statusline script | Zero subprocess cost; piggybacks on CC's native debouncing; same data fields |

**Key insight:** Every Rust daemon project reinvents some combination of (a) cross-platform sockets, (b) cross-platform FS events, (c) structured logging. The ecosystem has settled crates for each. Use them.

## Common Pitfalls

### Pitfall 1: `vibe-hook` slow-start blocks CC's tool loop

**What goes wrong:** If `vibe-hook` takes >200ms to exec-and-exit, CC's tool loop stalls because every `PreToolUse`/`PostToolUse` is synchronous. Rust cold-start with a full tokio runtime can hit 50-80ms on cold filesystem cache.

**Why it happens:** Tokio multi-thread runtime spawns multiple worker threads; debug builds are slower; loading shared libs takes time.

**How to avoid:**
1. Use `#[tokio::main(flavor = "current_thread")]` in `vibe-hook` — no worker pool.
2. Build `vibe-hook` with `[profile.release-hook] inherits = "release"; opt-level = "s"; lto = "thin"` and ship the release binary.
3. Minimize dependencies in `vibe-hook/Cargo.toml` — only `tokio` with `["rt", "io-util", "io-std", "macros", "net"]`, `interprocess`, `serde_json`, `tokio-util`.
4. Set internal timeouts: `tokio::time::timeout(Duration::from_millis(150), connect_and_send)` then exit 0 on expiry.

**Warning signs:** CC's tool spinner hitches visibly on every tool call; CC logs complain about hook timeouts.

### Pitfall 2: Session ID drift across streams

**What goes wrong:** The daemon receives a hook with `session_id = A`, a JSONL entry with `session_id = A` but different capitalization/UUID format, and later a `/status` poll with a different `session_id`. Metrics accumulate to three separate actors; the HUD shows all zeros.

**Why it happens:** Three independent sources write the UUID with slightly different formatting (hyphenated vs compact, lowercase vs uppercase). Hooks use `session_id`, JSONL uses `sessionId` (camelCase — verified in live session), statusline uses `session_id`.

**How to avoid:**
1. Normalize on the daemon boundary: always parse into `uuid::Uuid` (case-insensitive, hyphenation-agnostic), discard the string.
2. Single source of truth is `SessionStart.session_id`. Log any mismatch at WARN.
3. Explicit per-session heartbeat: actor emits `{session_id, last_seen}` to a trace file every 30s so drift surfaces in logs.
4. Integration test: run the daemon, synthesize all three streams with the same UUID in different formats, assert they route to the same actor.

**Warning signs:** `--dump <sid>` shows stale metrics while JSONL is clearly being written; `--dump` returns "session not found" for a session CC is actively using.

### Pitfall 3: Hooks fire before actor is created (SessionStart race)

**What goes wrong:** The very first event for a session is often SessionStart. If the actor isn't created eagerly, subsequent events may arrive before state is set up, causing routing failures.

**Why it happens:** Naive implementation creates actor only on first event. If events arrive out of order due to OS scheduling (unlikely over UDS but possible), early events are dropped.

**How to avoid:** Create actor lazily on first event for a `session_id` (per Pattern 2). Because `session_id` is in every hook payload and SessionStart typically fires first anyway, lazy creation is safe. Do NOT wait for SessionStart specifically — accept any event as "hello" for a session.

### Pitfall 4: JSONL schema changes silently break the tailer

**What goes wrong:** Anthropic ships a new CC version that renames `message.usage.input_tokens` or adds a new entry `type`. Daemon crashes on the new field or silently reports stale token counts.

**Why it happens:** The JSONL format is community-documented, not officially specified by Anthropic.

**How to avoid:**
1. Parse into a permissive struct with `#[serde(default)]` on every optional field.
2. Use `#[serde(other)]` or a fallback enum variant for unknown `type` values.
3. Log-and-skip any line that fails to parse — never `panic!` or `.unwrap()`.
4. Add a metric `jsonl_parse_errors_total` that increments on parse failure; surface in `--dump`.
5. Nightly CI: download latest CC via Homebrew, start a real session scripted with `expect`, diff the generated JSONL against the schema fixtures.

**Warning signs:** `jsonl_parse_errors_total > 0` in dump; token counts plateau even though CC is active.

### Pitfall 5: `active_tool_calls` counter drift (hooks best-effort)

**What goes wrong:** `PreToolUse` fires but `PostToolUse` is skipped (known issue anthropics/claude-code#6305). Counter reaches >0 and stays there forever. Phase 4's compact FSM will never fire.

**Why it happens:** CC ships hook events best-effort; any hook timeout or crash drops the matching half of the pair.

**How to avoid:**
1. Self-heal from JSONL: every assistant turn with `stop_reason == "end_turn"` or `"tool_use"` marks tool boundaries. Cross-check counter against JSONL tool_use blocks on every transcript parse; reconcile.
2. Timeout individual tool calls — if a `PreToolUse` with a given `tool_use_id` hasn't seen its `PostToolUse` within 10 minutes, decrement and log.
3. Phase 1 concern is instrumentation: log every drift event so Phase 4 can tune the FSM.

### Pitfall 6: Socket path conflicts / stale socket file

**What goes wrong:** Daemon crashes; the old `~/.vibe-copilot/daemon.sock` stays on disk; restart fails to bind.

**Why it happens:** UDS files are not auto-cleaned on crash.

**How to avoid:**
1. On daemon startup, attempt to connect to the existing socket. If the connection succeeds, another daemon is alive → abort with clear error.
2. If connection fails (e.g., "connection refused" / `ECONNREFUSED`), the socket is stale → unlink and bind fresh.
3. On Windows, `interprocess` handles named pipe cleanup differently; test explicitly.
4. Use PID-file at `~/.vibe-copilot/daemon.pid` to double-check ownership.

### Pitfall 7: `notify` silently drops events on macOS FSEvents coalescing

**What goes wrong:** macOS FSEvents coalesces rapid writes. notify's default config occasionally misses the *last* modification in a burst.

**Why it happens:** FSEvents batches events; the final event in a batch may coincide with a flush boundary.

**How to avoid:**
1. On `Modify`, always re-seek and read to EOF — don't trust event count.
2. Prefer `notify::Config::default().with_poll_interval(Duration::from_millis(500))` fallback for critical paths.
3. On reconnect or daemon restart, re-scan all `.jsonl` files once to catch anything missed.

### Pitfall 8: Windows IPC decision made too late

**What goes wrong:** Phase 1 is built assuming `tokio::net::UnixListener`; Phase 1 ships without Windows CI; Phase 6 notices breakage during release prep. Half the IPC and tailer code needs rewriting.

**Why it happens:** Windows is perceived as "phase 6 concern." Already flagged in STATE.md.

**How to avoid:**
1. `interprocess` is chosen before any socket code is written (confirmed).
2. Windows job in CI from Wave 1. Run the same integration tests on all three platforms from day one.
3. Do not merge any PR that only green on macOS.

### Pitfall 9: `--dump` CLI blocks daemon when output pipe full

**What goes wrong:** User runs `vibe-copilot --dump <sid> | less`, pauses the pager. Daemon's broadcast sender blocks because the dump subscriber's channel fills up, stalling other session actors.

**Why it happens:** Bounded channels + slow consumer = backpressure on producer.

**How to avoid:**
1. Dump subscriber uses `tokio::sync::broadcast::Receiver` which drops oldest on lag (`try_recv()` returns `Lagged`).
2. Emit a "dumped-by-dropping" counter so the issue surfaces.
3. Alternatively, use `tokio::sync::watch` for the latest-snapshot-only case — dump always reads current state, never queued.

## Code Examples

### Complete Cargo workspace manifest
```toml
# Source: STACK.md Workspace Layout section; matklad Large Rust Workspaces
# Cargo.toml (root)
[workspace]
resolver = "2"
members = ["crates/vibe-core", "crates/vibe-ipc", "crates/vibe-hook", "crates/vibe-daemon", "crates/vibe-cli"]

[workspace.package]
version = "0.1.0"
edition = "2021"
license = "MIT"
authors = ["Vibe Copilot Contributors"]

[workspace.dependencies]
# (listed in Standard Stack section above)
```

### Shared IPC protocol (vibe-ipc)
```rust
// Source: ARCHITECTURE.md §Pattern 2 + live JSONL schema
// crates/vibe-ipc/src/lib.rs
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DaemonRequest {
    Hook(HookPayload),
    Subscribe { session_id: Uuid, dump: bool },
    Ping,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HookPayload {
    pub session_id: Uuid,
    pub transcript_path: String,
    pub cwd: String,
    pub permission_mode: String,
    pub hook_event_name: HookEventName,
    #[serde(flatten)]
    pub specific: HookSpecific,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "hook_event_name", rename_all = "PascalCase")]
pub enum HookSpecific {
    SessionStart { source: String, model: Option<String> },
    UserPromptSubmit { prompt: String },
    PreToolUse { tool_name: String, tool_input: serde_json::Value, tool_use_id: String },
    PostToolUse { tool_name: String, tool_input: serde_json::Value, tool_response: serde_json::Value, tool_use_id: String },
    PreCompact { #[serde(default)] matcher: Option<String> },
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy)]
pub enum HookEventName {
    SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PreCompact,
}
```

### JSONL parser (permissive)
```rust
// Source: live session parse + Pitfall 4 defensive pattern
// crates/vibe-daemon/src/jsonl.rs
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(tag = "type")]
pub enum TranscriptEntry {
    #[serde(rename = "assistant")]
    Assistant {
        #[serde(rename = "sessionId")] session_id: uuid::Uuid,
        timestamp: chrono::DateTime<chrono::Utc>,
        message: AssistantMessage,
    },
    #[serde(rename = "user")]
    User {
        #[serde(rename = "sessionId")] session_id: uuid::Uuid,
        timestamp: chrono::DateTime<chrono::Utc>,
    },
    #[serde(other)]
    Unknown,  // log-and-skip
}

#[derive(Deserialize)]
pub struct AssistantMessage {
    pub model: String,
    #[serde(default)]
    pub usage: Option<Usage>,
    pub stop_reason: Option<String>,
}

#[derive(Deserialize, Default)]
pub struct Usage {
    #[serde(default)] pub input_tokens: u32,
    #[serde(default)] pub output_tokens: u32,
    #[serde(default)] pub cache_creation_input_tokens: u32,
    #[serde(default)] pub cache_read_input_tokens: u32,
}

impl Usage {
    pub fn context_used(&self) -> u32 {
        // Per statusline docs: input-only, excludes output_tokens
        self.input_tokens + self.cache_creation_input_tokens + self.cache_read_input_tokens
    }
}

pub fn context_window_size(model: &str) -> u32 {
    // From statusline docs; 200k default, 1M for extended-context models
    if model.contains("1m") || model.contains("extended") { 1_000_000 } else { 200_000 }
}
```

### Ring-buffered metrics update
```rust
// Source: ARCHITECTURE.md §Pattern 5
use std::collections::VecDeque;

pub struct TokenSample { pub t_ms: u64, pub output: u32, pub input: u32 }

pub struct Metrics {
    pub tokens_1s: VecDeque<TokenSample>,  // 60 samples
    pub tokens_60s: VecDeque<TokenSample>, // 60 samples
}

impl Metrics {
    pub fn on_assistant_turn(&mut self, t_ms: u64, usage: &Usage) {
        self.tokens_1s.push_back(TokenSample { t_ms, output: usage.output_tokens, input: usage.input_tokens });
        while self.tokens_1s.front().is_some_and(|s| t_ms - s.t_ms > 60_000) {
            self.tokens_1s.pop_front();
        }
        // Aggregate into 60s bucket if minute boundary crossed
    }

    pub fn tokens_per_min(&self) -> u32 {
        self.tokens_1s.iter().map(|s| s.output).sum::<u32>()
    }
}
```

### CC settings.json registration (for README / post-install script)
```json
// Source: code.claude.com/docs/en/hooks verified
// ~/.claude/settings.json — what the user (or our installer) adds
{
  "hooks": {
    "SessionStart": [{ "hooks": [{ "type": "command", "command": "vibe-hook", "timeout": 5 }] }],
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "command": "vibe-hook", "timeout": 5 }] }],
    "PreToolUse": [{ "hooks": [{ "type": "command", "command": "vibe-hook", "timeout": 5 }] }],
    "PostToolUse": [{ "hooks": [{ "type": "command", "command": "vibe-hook", "timeout": 5 }] }],
    "PreCompact": [{ "hooks": [{ "type": "command", "command": "vibe-hook", "timeout": 5 }] }]
  },
  "statusLine": {
    "type": "command",
    "command": "vibe-copilot status-bridge"
  }
}
```

Note: 5-second timeout is conservative; see Pitfall 1 for why we target <200ms actual. `command` hook type vs `http` hook type — STATE.md mandates UDS, so `command` + `vibe-hook` is the correct choice.

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `tokio::net::UnixListener` + `tokio::net::windows::named_pipe` (two code paths) | `interprocess 2.4.2` with `tokio` feature | interprocess 2.0 (2023), 2.4 (2024) | One code path across platforms; STATE.md mandates |
| `notify 5.x` manual debouncing | `notify 6.x` + `notify-debouncer-mini` | notify-debouncer-mini 0.3 (2024) | Correct event coalescing for free |
| JSONL parsing with `simd-json` for performance | `serde_json` (faster on small lines) | Benchmarks re-run 2024-2025 | Simpler deps; no SIMD fallback on ARM |
| `env_logger` + `log` | `tracing` + `tracing-subscriber` | Ecosystem shift 2022-2024 | Span-aware logging; required for Phase 2 MCP |
| `Arc<Mutex<HashMap>>` concurrent maps | `dashmap` | Ongoing | No await-holding; sharded |
| Polling CC state with `claude --print /status` subprocess | Statusline sidecar script piggybacking | CC statusline JSON feature (2025) | Zero-cost; richer data |

**Deprecated/outdated:**
- **`parity-tokio-ipc`**: less maintained; `interprocess` supersedes.
- **`warp`** for local HTTP: community moved to `axum`. (Not Phase 1 concern but noted for later.)
- **Per-session UDS sockets**: PRD draft pattern; research supersedes per ARCHITECTURE.md Anti-Pattern 1.

## Open Questions

1. **`rate_limits` absent on API-mode users** (METR-01/METR-02)
   - What we know: statusline docs confirm `rate_limits.*` only appears for Claude.ai Pro/Max subscribers after the first API response.
   - What's unclear: behavior for users with OAuth-linked accounts that switch modes mid-session.
   - Recommendation: display `"N/A"` in dump when field is absent; add a `auth_mode: subscription | api | unknown` field to session state derived from presence of `rate_limits`. Phase 3 config field `api_mode` hides the panel.

2. **`vibe-hook` cold-start budget on Windows** (Pitfall 1)
   - What we know: macOS/Linux cold-start for Rust release binaries is 20-50ms.
   - What's unclear: Windows `interprocess` named-pipe connect cost; antivirus scan overhead could push to 100-300ms.
   - Recommendation: measure in Wave 2 on a Windows CI runner; if >200ms p95, pre-spawn a lightweight broker process. Log a WARN in daemon if hook latency exceeds 150ms.

3. **Offset-table persistence format** (Pattern 4, Claude's Discretion)
   - Options: JSON file (simple, human-readable), SQLite (overkill), `sled` (added dep).
   - Recommendation: JSON file. Atomic rename for writes. Size grows linearly with session count; trim entries older than 30 days.

4. **`notify-debouncer-mini` vs `notify-debouncer-full`** (Pattern 4)
   - `-mini` is lighter; `-full` preserves event order and deduplicates more aggressively.
   - Recommendation: `-mini` for Phase 1. JSONL is append-only and order within a file doesn't matter (offset table handles it); cross-file ordering is per-session-actor.

5. **Subagent transcript tailing** (METR-06 subagent tracking)
   - Verified: subagent transcripts live under `~/.claude/projects/<proj>/<session_id>/subagents/agent-<id>.jsonl`.
   - What's unclear: do subagent turns' token usage roll up into the parent session's context window, or are they separate budgets?
   - Recommendation: for Phase 1, tail subagent files and emit a separate `subagent_tokens` counter. Surface both. Correct attribution is a Phase 3 HUD concern.

6. **Phase-aware tailer on CC `/clear` or session-resume**
   - `SessionStart.source` can be `startup | resume | clear | compact`. On `clear` or `compact`, the JSONL continues in the same file; on `resume`, same file; on `startup`, new file. Offset table handles this naturally.
   - What's unclear: does CC ever rotate/truncate a JSONL file? Live evidence shows no (files just grow).
   - Recommendation: handle the truncation case defensively (if file size < last offset, reset offset to 0).

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | `cargo test` built-in + `cargo-nextest` (recommended for speed) |
| Config file | `Cargo.toml` per-crate `[dev-dependencies]`; root `.cargo/config.toml` for test profile |
| Quick run command | `cargo nextest run -p vibe-daemon -E 'kind(lib) + kind(unit)'` |
| Full suite command | `cargo nextest run --workspace --all-features` |

Add `assert_json_diff 2`, `tempfile 3`, and `rstest 0.23` as dev-dependencies for fixture-driven tests.

### Phase Requirements → Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|--------------|
| DAEM-01 | Daemon binds UDS at `~/.vibe-copilot/daemon.sock` and accepts connections | integration | `cargo nextest run -p vibe-daemon --test ingress_binds_socket` | ❌ Wave 0 |
| DAEM-01 | On Windows, daemon binds named pipe `\\.\pipe\vibe-copilot` equivalent | integration (Win CI only) | `cargo nextest run -p vibe-daemon --test ingress_binds_socket --target x86_64-pc-windows-msvc` | ❌ Wave 0 |
| DAEM-01 | Stale socket unlinked on restart | integration | `cargo nextest run -p vibe-daemon --test stale_socket_recovery` | ❌ Wave 0 |
| DAEM-02 | Each of 5 hook payload variants parses into typed enum | unit | `cargo nextest run -p vibe-ipc hook_parsing::` | ❌ Wave 0 |
| DAEM-02 | Unknown hook event type deserializes to error variant (not panic) | unit | `cargo nextest run -p vibe-ipc hook_parsing::unknown_event` | ❌ Wave 0 |
| DAEM-03 | Actor created lazily on first event per `session_id` | integration | `cargo nextest run -p vibe-daemon --test actor_registry::lazy_creation` | ❌ Wave 0 |
| DAEM-03 | Two sessions with distinct IDs get distinct actors | integration | `cargo nextest run -p vibe-daemon --test actor_registry::isolation` | ❌ Wave 0 |
| DAEM-03 | Session ID normalization (case, hyphenation) routes to same actor | unit | `cargo nextest run -p vibe-core uuid_normalization` | ❌ Wave 0 |
| DAEM-05 | Tailer parses known JSONL assistant turn; token counts match fixture | integration | `cargo nextest run -p vibe-daemon --test jsonl_tailer::parses_fixture` | ❌ Wave 0 |
| DAEM-05 | Tailer resumes from persisted offset after daemon restart | integration | `cargo nextest run -p vibe-daemon --test jsonl_tailer::resume_after_restart` | ❌ Wave 0 |
| DAEM-05 | Unknown transcript entry type logs and skips (doesn't crash) | unit | `cargo nextest run -p vibe-daemon jsonl::unknown_type_skipped` | ❌ Wave 0 |
| DAEM-05 | File truncation (size < offset) handled cleanly | integration | `cargo nextest run -p vibe-daemon --test jsonl_tailer::truncation` | ❌ Wave 0 |
| DAEM-06 | Daemon survives CC session end (hook stream stops, actor stays warm) | integration | `cargo nextest run -p vibe-daemon --test lifecycle::session_end_survives` | ❌ Wave 0 |
| DAEM-06 | New session after old one routes correctly (no cross-talk) | integration | `cargo nextest run -p vibe-daemon --test lifecycle::multi_session_serial` | ❌ Wave 0 |
| METR-01 | Statusline POST updates `session_usage_pct`; absent field → `None` | unit | `cargo nextest run -p vibe-daemon metrics::status_poll` | ❌ Wave 0 |
| METR-02 | Weekly rate-limit % extracted from statusline JSON | unit | `cargo nextest run -p vibe-daemon metrics::weekly_rate_limit` | ❌ Wave 0 |
| METR-03 | `context_window_pct` = `(input + cache_create + cache_read) / context_window_size` | unit | `cargo nextest run -p vibe-daemon metrics::context_pct` | ❌ Wave 0 |
| METR-03 | Model `<synthetic>` assistant turns filtered from aggregation | unit | `cargo nextest run -p vibe-daemon metrics::synthetic_filtered` | ❌ Wave 0 |
| METR-04 | Rolling 60s tokens/min = sum of output tokens in last 60 samples | unit | `cargo nextest run -p vibe-daemon metrics::tokens_per_min` | ❌ Wave 0 |
| METR-04 | Samples older than 60s evicted from ring | unit | `cargo nextest run -p vibe-daemon metrics::ring_eviction` | ❌ Wave 0 |
| METR-06 | PreToolUse of `Bash` with `tool_use_id` becomes `active_tool.name = "Bash"` | integration | `cargo nextest run -p vibe-daemon --test tool_tracking::pre_tool_use` | ❌ Wave 0 |
| METR-06 | `agent_type` field (when present) populates `active_agent` | unit | `cargo nextest run -p vibe-daemon metrics::subagent_tracking` | ❌ Wave 0 |
| METR-07 | PreToolUse + PostToolUse pair → `active_tool_calls` goes 0 → 1 → 0 | integration | `cargo nextest run -p vibe-daemon --test tool_tracking::pair_delta` | ❌ Wave 0 |
| METR-07 | Unpaired PreToolUse (no matching Post) does not leak counter forever (self-heal from JSONL) | integration | `cargo nextest run -p vibe-daemon --test tool_tracking::self_heal` | ❌ Wave 0 |
| (cross-cutting) | End-to-end: start daemon, simulate 5 hooks + JSONL append, `--dump` emits expected snapshot | integration | `cargo nextest run -p vibe-cli --test dump_e2e` | ❌ Wave 0 |

### Sampling Rate

- **Per task commit:** `cargo nextest run -p <crate-under-change> --lib` (unit tests for the crate being modified; <10s)
- **Per wave merge:** `cargo nextest run --workspace --lib --tests` (all unit + integration; <60s target)
- **Phase gate:** `cargo nextest run --workspace --all-features` on all three platforms (macOS, Linux, Windows) green before `/gsd:verify-work`
- **Additional gates for phase completion:**
  - `cargo clippy --workspace --all-targets -- -D warnings` (lint-clean)
  - `cargo fmt --check`
  - `cargo deny check` (licenses, advisories, duplicate deps)
  - Live smoke: launch daemon, attach to a real CC session, verify `--dump` streams ≥10 snapshots

### Wave 0 Gaps

All test infrastructure must be built — this is a greenfield project.

- [ ] `crates/vibe-daemon/tests/ingress_binds_socket.rs` — covers DAEM-01 (UDS bind + accept)
- [ ] `crates/vibe-daemon/tests/stale_socket_recovery.rs` — covers DAEM-01 (restart after crash)
- [ ] `crates/vibe-daemon/tests/actor_registry.rs` — covers DAEM-03 (lazy creation, isolation)
- [ ] `crates/vibe-daemon/tests/jsonl_tailer.rs` — covers DAEM-05 (parse + offset persistence + truncation)
- [ ] `crates/vibe-daemon/tests/lifecycle.rs` — covers DAEM-06 (daemon persistence across sessions)
- [ ] `crates/vibe-daemon/tests/tool_tracking.rs` — covers METR-06/07 (PreToolUse/PostToolUse pairing)
- [ ] `crates/vibe-cli/tests/dump_e2e.rs` — end-to-end verification of `--dump`
- [ ] `crates/vibe-daemon/tests/fixtures/` — capture representative JSONL lines (user, assistant, system, attachment, unknown), statusline payloads, hook payloads; synth from real sessions on this machine
- [ ] `crates/vibe-daemon/tests/common/mod.rs` — shared harness: `spawn_test_daemon() -> TestDaemon` with auto-cleanup of socket + temp dirs
- [ ] `.github/workflows/ci.yml` — matrix for `ubuntu-latest`, `macos-14`, `windows-latest`; install toolchain; `cargo nextest run --workspace`
- [ ] `.cargo/nextest.toml` — test profile config (60s default timeout; slow-test report)
- [ ] Install `cargo-nextest`: documented in README and CI

No additional test framework install needed beyond `cargo-nextest`; `assert_json_diff`, `tempfile`, and `rstest` are dev-deps added to workspace.

## Sources

### Primary (HIGH confidence)

- [Claude Code Hooks Reference](https://code.claude.com/docs/en/hooks) — all 5 hook event schemas, common fields, `hookSpecificOutput.additionalContext`, exit codes, timeout defaults, settings.json registration format
- [Claude Code Statusline Reference](https://code.claude.com/docs/en/statusline) — complete stdin JSON schema including `rate_limits.five_hour`/`seven_day`, `context_window.current_usage`, `cost.*` fields, refresh triggers (after assistant messages; 300ms debounce)
- [interprocess crate v2.4.2 on docs.rs](https://docs.rs/interprocess/2.4.2) — cross-platform local socket API; `tokio` feature enables async
- [notify crate](https://docs.rs/notify) — `recommended_watcher`, `RecursiveMode`, event handler trait
- [tokio docs](https://docs.rs/tokio) — `current_thread` vs multi-thread runtime, `tokio::sync::mpsc`/`broadcast`, `JoinSet`
- [tokio_util::codec::LengthDelimitedCodec](https://docs.rs/tokio-util/latest/tokio_util/codec/length_delimited/) — frame codec
- [directories crate](https://docs.rs/directories) — platform config paths
- Live Claude Code session JSONL on this machine: `/Users/hanksha/.claude/projects/-Users-hanksha-Code-vibe-copilot/52f1d667-56c2-4ef0-bc8d-bcc628e4b6be.jsonl` — verified actual transcript schema, entry types, `message.usage` structure, `sessionId` camelCase
- Upstream research artifacts:
  - `.planning/research/STACK.md` — full stack verification, anti-recommendations
  - `.planning/research/ARCHITECTURE.md` — component topology, patterns, anti-patterns
  - `.planning/research/SUMMARY.md` — executive summary and pitfall catalog
  - `.planning/research/PITFALLS.md` (referenced but not read in this pass — treat as context)

### Secondary (MEDIUM confidence)

- [Fazm — Claude Code Previous Sessions via JSONL Transcripts](https://fazm.ai/blog/claude-code-previous-sessions-jsonl-transcripts) — community documentation of JSONL format, cross-referenced against live session
- [notify-debouncer-mini on crates.io](https://crates.io/crates/notify-debouncer-mini) — debouncer pattern
- [rust-analyzer tail offset patterns] — prior art for offset-table JSONL tailing (via codebase reference, not a single URL)

### Tertiary (LOW confidence — validate empirically)

- `linemux` reliability at scale — lower traffic crate; rolled-our-own fallback documented
- Windows named-pipe cold-start cost under antivirus (Pitfall 1) — needs measurement on real Windows runner

## Metadata

**Confidence breakdown:**
- Standard stack: **HIGH** — all crates verified on docs.rs with exact versions; upstream research artifacts consistent; live CC JSONL on this machine confirms transcript schema
- Architecture: **HIGH** — ARCHITECTURE.md patterns are consistent with STACK.md and the verified CC hook/statusline docs; no contradictions; single-UDS pattern already accepted in STATE.md
- Pitfalls: **HIGH** — most backed by primary GitHub issues (anthropics/claude-code#6305 etc.), STATE.md blockers list, and live-session testing; `vibe-hook` cold-start on Windows remains unmeasured (documented as Open Question #2)

**Research date:** 2026-04-19
**Valid until:** 2026-05-19 (30 days — stack is stable but `rmcp`/Tauri evolve quickly; Phase 1 scope is daemon-only so no urgent re-validation needed during implementation)
