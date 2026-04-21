# Phase 2: MCP Server + vibe-phase Skill - Research

**Researched:** 2026-04-21
**Domain:** MCP Rust server (rmcp), Claude Code session identity, UDS proxy architecture, CC skill conventions
**Confidence:** HIGH (rmcp API, skill format, CC registration); MEDIUM (session ID workaround); LOW (one item — see Open Questions)

---

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
- `vibe-mcp` is a **separate binary** from the daemon in Phase 2 (Phase 6 merges them)
- Stateless MCP proxy: all state lives in the daemon
- CC registers it in `~/.claude.json` as an MCP stdio server (user scope, `-s user`)
- On startup, `vibe-mcp` reads `CLAUDE_SESSION_ID` from the environment and sends `RegisterMcpClient { session_id }` as first UDS message
- Daemon routes subsequent tool calls by connection identity, not per-call session_id parameter
- `request_compact`: returns UUID immediately, stores pending-compact record, no downstream triggers
- `phase_complete`: captures payload in session state only, no downstream triggers
- Four tools: `phase_start`, `phase_complete`, `request_compact`, `session_state`
- IPC extensions: `RegisterMcpClient`, `PhaseStart`, `PhaseComplete`, `RequestCompact` added to `DaemonRequest`
- Add `current_phase_id`, `current_phase_name` to `vibe_core::Metrics` (METR-08)
- `skills/vibe-phase/SKILL.md` — single file, self-contained markdown

### Claude's Discretion
- Exact wire format for `RegisterMcpClient` response from daemon (Ack is fine)
- Whether `session_state` reuses `SubscribeDump` semantics or gets its own `GetSnapshot { session_id }` variant
- Internal connection-map structure in daemon (HashMap<connection_id, session_id>)
- Ring-buffer / snapshot strategy for `session_state` response latency
- Exact `SKILL.md` wording
- Whether `request_compact` pending records use VecDeque or simple Option in session state
- rmcp crate version (researcher must verify current stable API)

### Deferred Ideas (OUT OF SCOPE)
- HUD displaying current phase (Phase 3)
- Compact orchestrator consuming `phase_complete` and `request_compact` (Phase 4)
- Audit log of phase events (Phase 4 owns `compacts.jsonl`)
- Phase history persistence (in-memory only in Phase 2)
- Multi-session MCP clients
- Merging `vibe-mcp` and daemon into single binary (Phase 6)
- OS-native notifications (v2)
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| DAEM-04 | Daemon runs as MCP stdio server exposing: `phase_start`, `phase_complete`, `request_compact`, `session_state` | rmcp 1.5.0 with `transport-io` feature; `#[tool]` macro on `VibeMcpServer` struct; `ServerHandler` trait |
| METR-08 | Tracks current phase name and number when `phase_start` MCP call received | Add `current_phase_id: Option<String>` and `current_phase_name: Option<String>` to `Metrics`; `PhaseStart` `DaemonRequest` variant routes to session actor |
| SKIL-01 | `vibe-phase` CC skill teaches Claude to call `phase_start(phase_id, description, expected_steps)` at phase start | CC skill YAML frontmatter + markdown body in `skills/vibe-phase/SKILL.md` |
| SKIL-02 | `vibe-phase` CC skill teaches Claude to call `phase_complete(phase_id, summary, next_steps)` at phase end | Same file; description field triggers auto-load |
| SKIL-03 | Skill is self-contained and installable as a single file in `skills/vibe-phase/` | `.claude/skills/vibe-phase/SKILL.md` (project scope) or `~/.claude/skills/vibe-phase/SKILL.md` (personal) |
</phase_requirements>

---

## Summary

Phase 2 introduces two deliverables: a `vibe-mcp` Rust binary that speaks MCP stdio and proxies four tool calls to the daemon over UDS, and a `skills/vibe-phase/SKILL.md` that teaches Claude when and how to call those tools.

The MCP layer is built on **rmcp 1.5.0** (official Rust SDK for Model Context Protocol, April 2026). The `#[tool_router]` + `#[tool]` + `#[tool_handler]` macro triad generates all JSON Schema, routing, and capability advertisement automatically. The server struct holds an `Arc<Mutex<interprocess::local_socket::tokio::Stream>>` (or a reconnect handle) to the daemon UDS and a `ConnectionId` established during the `RegisterMcpClient` handshake. Each tool call serializes a `DaemonRequest` frame, sends it, and awaits a `DaemonResponse` frame — all within rmcp's 60-second tool timeout.

The most significant architectural finding is that **`CLAUDE_SESSION_ID` does not exist as an environment variable in Claude Code today** (as of April 2026, it is an open feature request — GH issue #25642). This contradicts the CONTEXT.md assumption. The workaround is straightforward: require the session_id to be passed as a `--session-id` CLI argument to `vibe-mcp` at registration time, with `${CLAUDE_SESSION_ID}` used as the value substitution in the `~/.claude.json` MCP server entry — because CC does support `${CLAUDE_SESSION_ID}` as a **skill string substitution variable** (available inside SKILL.md content), not as an env var passed to stdio child processes. The planner must decide between two alternatives documented in Open Questions.

The CC skill convention is simple and well-documented: `SKILL.md` with YAML frontmatter + markdown body, in `.claude/skills/<name>/SKILL.md` (project) or `~/.claude/skills/<name>/SKILL.md` (personal). The `description` field controls auto-loading; no triggers or hooks are needed for the phase-signaling use case.

**Primary recommendation:** Use rmcp 1.5.0 with `server + transport-io + macros + schemars` features; resolve session identity via `args` at registration time, not env var; keep the skill file under 200 lines with clear examples of both tool calls.

---

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| rmcp | 1.5.0 | MCP stdio server — tool registration, JSON Schema, stdio transport | Official Anthropic Rust SDK; 4.7M+ downloads; `#[tool]` macros eliminate boilerplate |
| schemars | 1.0 | JSON Schema generation from Rust structs | Required by rmcp `schemars` feature for parameter validation |
| tokio | 1 (workspace) | Async runtime | Already in workspace |
| interprocess | 2.4.2 (workspace) | UDS connection from vibe-mcp to daemon | Already in workspace; Phase 1 proven this works |
| serde / serde_json | 1 (workspace) | Frame serialization | Already in workspace |
| uuid | 1 (workspace) | Generate CompactRequestId | Already in workspace |
| bytes | 1 (workspace) | LengthDelimitedCodec frames | Already in workspace |
| tokio-util | 0.7 (workspace) | Framed codec | Already in workspace |
| futures | 0.3 (workspace) | StreamExt / SinkExt | Already in workspace |
| anyhow | 1 (workspace) | Error handling | Already in workspace |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| async-trait | 0.1 | Required by rmcp's `ServerHandler` | Included transitively by rmcp; may need explicit dep if using in vibe-mcp |
| clap | 4.5 (workspace) | `--session-id` CLI arg parsing | For session ID injection (see Open Questions) |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| rmcp 1.5.0 | mcp-rs or rust-mcp-schema | rmcp is the official SDK; others are thin type-only layers |
| `#[tool]` macros | Hand-written JSON schema | Macros are correct and maintained; hand-rolling is error-prone |
| interprocess UDS | tokio::net::UnixListener | interprocess 2.4.2 is already proven in Phase 1; Windows compatibility |

**Installation (new crate `crates/vibe-mcp/Cargo.toml`):**
```bash
# Add to workspace Cargo.toml [workspace.dependencies]:
rmcp = { version = "1.5.0", features = ["server", "transport-io", "macros", "schemars"] }
schemars = "1.0"
```

---

## Architecture Patterns

### Recommended Project Structure

```
crates/vibe-mcp/
├── Cargo.toml               # bin = "vibe-mcp", depends on vibe-ipc + vibe-core + rmcp
└── src/
    ├── main.rs              # CLI (--session-id arg), calls server::run()
    ├── server.rs            # VibeMcpServer struct, #[tool_router], ServerHandler impl
    └── uds_client.rs        # UdsClient: connect, send_request, recv_response helpers
```

IPC additions (in existing crates):
```
crates/vibe-ipc/src/lib.rs   # Add RegisterMcpClient, PhaseStart, PhaseComplete, RequestCompact variants
crates/vibe-core/src/lib.rs  # Add current_phase_id, current_phase_name to Metrics
crates/vibe-daemon/src/
├── hooks/server.rs           # Add connection-map routing for RegisterMcpClient + new variants
└── session.rs                # Add PhaseEvent to SessionEvent, apply_phase_start/complete
skills/
└── vibe-phase/
    └── SKILL.md              # The skill file (installed to project .claude/skills/ or personal)
```

### Pattern 1: rmcp Tool Server with Shared State

**What:** `VibeMcpServer` struct holds a `UdsClient` wrapped in `Arc<tokio::sync::Mutex<UdsClient>>`. The `#[tool_router]` + `#[tool_handler]` macros on `impl VibeMcpServer` generate all plumbing.

**When to use:** Any rmcp server that needs mutable shared state across tool calls.

```rust
// Source: https://github.com/modelcontextprotocol/rust-sdk (counter.rs example)
use rmcp::{ServerHandler, model::*, tool, tool_router, tool_handler, transport::stdio};
use schemars::JsonSchema;
use serde::Deserialize;
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Clone)]
pub struct VibeMcpServer {
    uds: Arc<Mutex<UdsClient>>,
    tool_router: ToolRouter<VibeMcpServer>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct PhaseStartParams {
    /// Unique identifier for this phase (e.g. "auth-01")
    phase_id: String,
    /// Human-readable description of what this phase accomplishes
    description: String,
    /// Approximate number of distinct steps planned
    expected_steps: u32,
}

#[tool_router]
impl VibeMcpServer {
    pub fn new(uds: UdsClient) -> Self {
        Self {
            uds: Arc::new(Mutex::new(uds)),
            tool_router: Self::tool_router(),
        }
    }

    #[tool(description = "Signal the start of a phase boundary. Call at the beginning of a clearly scoped unit of work.")]
    async fn phase_start(
        &self,
        Parameters(PhaseStartParams { phase_id, description, expected_steps }): Parameters<PhaseStartParams>,
    ) -> Result<CallToolResult, McpError> {
        let req = vibe_ipc::DaemonRequest::PhaseStart { phase_id, description, expected_steps };
        let resp = self.uds.lock().await.send_request(req).await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        match resp {
            vibe_ipc::DaemonResponse::Ack => {
                Ok(CallToolResult::success(vec![Content::text("phase started")]))
            }
            vibe_ipc::DaemonResponse::Error { message } => {
                Err(McpError::internal_error(message, None))
            }
            _ => Err(McpError::internal_error("unexpected response", None)),
        }
    }
}

#[tool_handler]
impl ServerHandler for VibeMcpServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::V_2024_11_05,
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            server_info: Implementation::from_build_env(),
            instructions: Some("Vibe Copilot phase-signaling MCP server".to_string()),
        }
    }
}

// main.rs
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let session_id: uuid::Uuid = /* parse from CLI --session-id */;
    let uds = UdsClient::connect_and_register(session_id).await?;
    let service = VibeMcpServer::new(uds).serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
```

### Pattern 2: UDS Client Proxy (Connection-time Registration)

**What:** On startup, `UdsClient::connect_and_register()` opens the interprocess UDS connection (same `LengthDelimitedCodec` + `Framed` as Phase 1), sends `RegisterMcpClient { session_id }`, awaits `Ack`. Subsequent `send_request()` calls reuse the same connection.

**When to use:** This is the only supported pattern given the locked design.

```rust
// Source: Phase 1 hook/server.rs pattern (interprocess + LengthDelimitedCodec)
use futures::{SinkExt, StreamExt};
use interprocess::local_socket::{tokio::prelude::*, GenericFilePath, ToFsName};
use tokio_util::codec::{Framed, LengthDelimitedCodec};

pub struct UdsClient {
    framed: Framed<interprocess::local_socket::tokio::Stream, LengthDelimitedCodec>,
}

impl UdsClient {
    pub async fn connect_and_register(session_id: uuid::Uuid) -> anyhow::Result<Self> {
        let socket_path = vibe_daemon::hooks::server::daemon_socket_path()?;
        let conn = interprocess::local_socket::tokio::Stream::connect(socket_path).await?;
        let mut framed = Framed::new(conn, LengthDelimitedCodec::new());

        // Registration handshake — first message establishes connection identity
        let reg = vibe_ipc::DaemonRequest::RegisterMcpClient { session_id };
        framed.send(bytes::Bytes::from(serde_json::to_vec(&reg)?)).await?;

        // Await Ack
        let frame = framed.next().await
            .ok_or_else(|| anyhow::anyhow!("daemon closed connection"))??;
        let resp: vibe_ipc::DaemonResponse = serde_json::from_slice(&frame)?;
        if !matches!(resp, vibe_ipc::DaemonResponse::Ack) {
            anyhow::bail!("registration rejected: {:?}", resp);
        }
        Ok(Self { framed })
    }
}
```

### Pattern 3: CC Registration (mcpServers in ~/.claude.json)

**What:** MCP stdio servers go in the `projects.<path>.mcpServers` object of `~/.claude.json` (project-scoped) or at the top-level `mcpServers` (user-scoped via `claude mcp add -s user`).

**When to use:** User scope (`-s user`) makes vibe-mcp available across all projects.

```bash
# Register via CLI (writes to ~/.claude.json user-scope):
claude mcp add -s user vibe-phase -- /path/to/vibe-mcp --session-id SESSION_PLACEHOLDER

# Or directly in ~/.claude.json (project entry under projects.<path>.mcpServers):
# {
#   "type": "stdio",
#   "command": "/path/to/vibe-mcp",
#   "args": ["--session-id", "???"]
# }
```

**CRITICAL:** `mcpServers` is NOT in `~/.claude/settings.json` — it lives in `~/.claude.json` (user-level) or `.mcp.json` (project-level). The CONTEXT.md reference to `~/.claude/settings.json` is incorrect.

### Pattern 4: Session State Tool — One-Shot GetSnapshot

**What:** `session_state` should use a new `DaemonRequest::GetSnapshot { session_id }` variant rather than reusing `SubscribeDump`. `SubscribeDump` streams indefinitely (loop + sleep) which would block the MCP connection. A one-shot variant returns immediately.

**When to use:** Always for `session_state` tool. The daemon ingress loop already has the connection-map (from `RegisterMcpClient`), so `session_id` is implicit — the handler looks it up from the connection identity.

```rust
// In DaemonRequest (vibe-ipc):
GetSnapshot,  // session_id inferred from connection identity in daemon ingress

// In DaemonResponse — reuse existing Snapshot(SessionSnapshot) variant
```

### Anti-Patterns to Avoid

- **Blocking tool calls in rmcp:** Never `await` anything longer than a few seconds inside a `#[tool]` method. MCP has a 60s tool timeout. Daemon round-trips should be <100ms; add a `tokio::time::timeout()` of ~5s.
- **Spawning a new UDS connection per tool call:** Opens/closes are expensive. One persistent connection per vibe-mcp process lifetime.
- **Using `SubscribeDump` for `session_state`:** It loops indefinitely — it will block the MCP connection until the client disconnects.
- **Streaming MCP for stdio:** The `transport-streamable-http-server` feature is for HTTP. For stdio, only `transport-io` is needed.
- **Holding the `Mutex<UdsClient>` across `.await`:** This would serialize all tool calls. Fine for Phase 2 (one CC session = one MCP client), but document it.

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| MCP protocol (initialize, tools/list, tools/call) | Custom JSON-RPC handler | rmcp 1.5.0 with `#[tool]` macros | Protocol has 15+ message types; error codes, capabilities negotiation, schema advertising all handled |
| JSON Schema for tool parameters | Manual schema strings | `schemars::JsonSchema` derive + rmcp `schemars` feature | Schema must match Rust struct exactly; schemars derives it from the type |
| Tool routing (dispatch tool name to handler) | `match tool_name` dispatch | `#[tool_router]` macro | Macro generates type-safe dispatch with correct error handling |
| Server capability advertisement | `get_info()` with manual JSON | `ServerCapabilities::builder().enable_tools().build()` | rmcp builder handles all capability fields |
| Length-prefixed framing | Custom frame codec | `LengthDelimitedCodec` (tokio-util) | Already proven in Phase 1 |

**Key insight:** rmcp's macro system generates ~200 lines of protocol boilerplate per tool. Building a 4-tool MCP server by hand would require ~800 lines of fragile JSON-RPC plumbing. Use the macros.

---

## Common Pitfalls

### Pitfall 1: CLAUDE_SESSION_ID Does Not Exist as Env Var

**What goes wrong:** `vibe-mcp` reads `std::env::var("CLAUDE_SESSION_ID")` and gets `Err(NotPresent)`. The `RegisterMcpClient` handshake has no session_id and the daemon cannot route tool calls.

**Why it happens:** CC does not set `CLAUDE_SESSION_ID` (or `CLAUDE_CODE_SESSION_ID`) as an environment variable for MCP stdio child processes. This is an open feature request (GH issue #25642, open as of Feb 2026). The `${CLAUDE_SESSION_ID}` token exists only as a **skill string substitution** inside `SKILL.md` content, not as an OS-level env var in the process environment.

**How to avoid:** See Open Questions — two viable alternatives. The planner must pick one before writing the implementation plan.

**Warning signs:** `RegisterMcpClient` logs show `session_id = 00000000-0000-0000-0000-000000000000` (nil UUID) or the binary exits immediately.

### Pitfall 2: mcpServers Config Goes in Wrong File

**What goes wrong:** Developer adds `mcpServers` to `~/.claude/settings.json` and the MCP server never loads. No error is shown — CC silently ignores it.

**Why it happens:** CC reads `mcpServers` from `~/.claude.json` (user scope) or `.mcp.json` (project scope). `settings.json` does not support `mcpServers`. This is a documented but hard-to-discover gotcha (GH issue #24477).

**How to avoid:** Always use `claude mcp add -s user vibe-phase -- ...` to register, or edit `~/.claude.json` directly. Never `~/.claude/settings.json`.

**Warning signs:** `claude mcp list` does not show `vibe-phase`.

### Pitfall 3: tool_router Struct Field Name Must Match Exactly

**What goes wrong:** `#[tool_router]` generates code that references `self.tool_router` by name. If the struct field is named differently (e.g., `router`), compilation fails with an inscrutable macro error.

**Why it happens:** The `#[tool_router]` proc-macro generates `Self::tool_router()` (the constructor) and expects `self.tool_router` (the field). These names must match.

**How to avoid:** Always name the field `tool_router: ToolRouter<Self>` in the struct definition.

**Warning signs:** `error[E0609]: no field 'tool_router' on type...` during compile.

### Pitfall 4: Daemon Connection-Map Deadlock Under Concurrent Ingress

**What goes wrong:** New `RegisterMcpClient` handler holds `Mutex<RegistryHandle>` while awaiting the UDS response frame. Simultaneously, a hook arrives and tries to acquire the same lock → deadlock.

**Why it happens:** Same root cause as the Phase 1 `SubscribeDump` deadlock (documented in STATE.md decision log).

**How to avoid:** The connection-map for MCP clients should NOT be inside `RegistryHandle`. Use a separate `Arc<DashMap<ConnectionId, SessionId>>` in the ingress task. Never hold the registry mutex across `.await`.

**Warning signs:** Daemon becomes unresponsive after first MCP tool call during concurrent hook traffic.

### Pitfall 5: schemars Version Mismatch

**What goes wrong:** rmcp 1.5.0 depends on `schemars 1.0`. If your workspace pins `schemars = "0.8"`, the `JsonSchema` derive fails to satisfy rmcp's trait bounds.

**Why it happens:** schemars 1.0 is a breaking change from 0.8; both versions can coexist but `JsonSchema` impls are different traits.

**How to avoid:** Use `schemars = "1.0"` in the workspace manifest. Do not use `schemars = "0.8"`.

**Warning signs:** `the trait bound T: schemars::JsonSchema is not satisfied` even though `#[derive(JsonSchema)]` is present.

### Pitfall 6: CC Skill Auto-loading Requires description Field

**What goes wrong:** Skill installs but Claude never calls `phase_start` or `phase_complete` because the skill description doesn't match common conversational patterns.

**Why it happens:** CC loads skill descriptions into context at session start (truncated at 1,536 chars). Claude decides whether to invoke the skill based on the description match. If the description is vague or missing, the skill never auto-triggers.

**How to avoid:** Front-load the trigger phrases in `description`. Include explicit examples of when to invoke the tools in the markdown body. The `when_to_use` field is additive for description matching.

**Warning signs:** `/vibe-phase` works when invoked manually but Claude never calls it automatically.

---

## Code Examples

### DaemonRequest New Variants

```rust
// Source: crates/vibe-ipc/src/lib.rs (extend existing enum)
// These go in the existing #[serde(tag = "kind", rename_all = "snake_case")] enum

RegisterMcpClient {
    session_id: uuid::Uuid,
},
PhaseStart {
    phase_id: String,
    description: String,
    expected_steps: u32,
},
PhaseComplete {
    phase_id: String,
    summary: String,
    next_steps: String,
},
RequestCompact,   // No params; daemon generates request_id
GetSnapshot,      // session_id inferred from connection identity

// New DaemonResponse variants:
CompactRequestId {
    request_id: String,   // UUID string
},
```

### Metrics Extension (METR-08)

```rust
// Source: crates/vibe-core/src/lib.rs — extend existing Metrics struct
pub struct Metrics {
    // ... existing fields ...
    pub current_phase_id: Option<String>,    // METR-08
    pub current_phase_name: Option<String>,  // METR-08 (description)
}
```

### SKILL.md Frontmatter Pattern

```yaml
# Source: Official CC skills docs (code.claude.com/docs/en/skills)
# Location: .claude/skills/vibe-phase/SKILL.md OR skills/vibe-phase/SKILL.md
---
name: vibe-phase
description: |
  Phase boundary signaling for vibe-copilot. Call phase_start at the beginning of a
  clearly scoped unit of work. Call phase_complete when that unit is done and verifiable.
  Use whenever starting a new implementation phase, completing a feature branch, or
  finishing a logical chunk of work with clear success criteria.
---

# vibe-phase — Phase Boundary Signaling

You have access to vibe-copilot MCP tools. Use them to signal phase boundaries so the
daemon can track progress and trigger compaction at clean points.

## When to call phase_start

Call `phase_start` at the beginning of any clearly scoped unit of work:
- Starting implementation of a new feature or component
- Beginning a refactor with a defined scope
- Starting work on a well-specified task from a plan

## When to call phase_complete

Call `phase_complete` when the phase is verifiably done:
- All planned changes are implemented and tests pass
- The feature is functional and reviewable
- You have a clear summary of what was accomplished

## Tool signatures

**phase_start(phase_id, description, expected_steps)**
- `phase_id`: Short unique identifier (e.g. "auth-middleware", "refactor-session-store")
- `description`: One sentence describing what this phase accomplishes
- `expected_steps`: Approximate number of discrete steps you plan to take (1–20)

**phase_complete(phase_id, summary, next_steps)**
- `phase_id`: Same identifier used in phase_start
- `summary`: What was accomplished (2–4 sentences)
- `next_steps`: What comes next (comma-separated or brief list)

## Example

Start of a session working on the auth layer:
```
phase_start("auth-jwt", "Add JWT validation middleware to all API routes", 5)
```

After completing:
```
phase_complete("auth-jwt", "Implemented JWT middleware with token rotation. All 12 auth tests pass.", "Add rate limiting, write integration tests for token expiry")
```
```

### Daemon Ingress: Connection Map Pattern

```rust
// Source: Derived from Phase 1 server.rs design + Pitfall 4 fix
// In vibe-daemon/src/hooks/server.rs — alongside existing run_ingress()

// New: connection identity map (separate from RegistryHandle to avoid lock contention)
pub type McpConnectionMap = Arc<DashMap<u64, uuid::Uuid>>; // connection_id → session_id

// handle_connection receives an Arc<McpConnectionMap> alongside the registry.
// On RegisterMcpClient { session_id } — insert into map, send Ack.
// On PhaseStart / PhaseComplete / RequestCompact / GetSnapshot:
//   1. Look up session_id from map (no lock held)
//   2. Look up actor sender from registry.registry.get(&session_id) (DashMap, no Mutex)
//   3. Send SessionEvent to actor, await oneshot response
//   4. Send DaemonResponse frame back over the MCP connection
```

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Custom JSON-RPC handler | rmcp macros (`#[tool]`, `#[tool_router]`) | rmcp 0.x → 1.x (2026-03) | Eliminates ~200 lines of boilerplate per tool |
| schemars 0.8 | schemars 1.0 | 2025-2026 | Breaking trait change; must use 1.0 with rmcp 1.x |
| `~/.claude/settings.json` for MCP | `~/.claude.json` (user) or `.mcp.json` (project) | CC settings refactor | `settings.json` silently ignores `mcpServers` |
| `.claude/commands/skill.md` | `.claude/skills/skill-name/SKILL.md` | CC skills unification (2025) | Commands still work; skills are recommended; both equivalent |

**Deprecated/outdated:**
- rmcp 0.3 "server" + "transport-io" features: Still valid API shape but outdated version — use 1.5.0
- `schemars = "0.8"`: Incompatible with rmcp 1.x `JsonSchema` trait bounds
- `hooks` frontmatter in SKILL.md: Valid CC feature but not needed for vibe-phase (no PreToolUse enforcement)

---

## Open Questions

### 1. CLAUDE_SESSION_ID: Two Viable Alternatives for the Planner

**What we know:** CC does not set `CLAUDE_SESSION_ID` as an env var for MCP stdio child processes (confirmed: open GH issue #25642 as of Feb 2026). `${CLAUDE_SESSION_ID}` exists only as a skill template variable inside SKILL.md content at invocation time.

**What's unclear:** Which alternative is more robust for a developer installing vibe-copilot.

**Two options — planner picks one:**

**Option A: Require `--session-id` CLI argument, no env var**
- `vibe-mcp --session-id <uuid>` is passed as `args` in the mcpServers config
- User or installer script must pass the correct session UUID when registering
- For user-scope registration this is awkward: the UUID must be known at registration time, but CC spawns one vibe-mcp process per session restart
- **Verdict:** Workable if `vibe-mcp` exits gracefully when no session is found (daemon returns Error), and is re-launched per CC session. This is how CC stdio servers work — they are spawned fresh per session.

**Option B: Use nil UUID at registration, let daemon track by connection (no session routing in Phase 2)**
- `RegisterMcpClient { session_id: Uuid::nil() }` — daemon stores connection without session association
- Tool calls work without session routing: daemon applies phase state to a "current session" or returns an error if no session found
- Simple but loses multi-session safety
- **Verdict:** Acceptable for Phase 2 (CONTEXT.md defers multi-session to v2), but means `--dump` won't show phase info until Phase 3 connects the dots

**Recommendation:** Option A with the understanding that CC spawns a fresh stdio process per session. The installer should register with a placeholder and document that session_id is set from the CC session context. Investigate whether `${lastSessionId}` from the project state in `~/.claude.json` can be used as a fallback.

### 2. Skill Install Location: Project vs. Personal

**What we know:** `skills/vibe-phase/SKILL.md` in the project root is NOT a CC-recognized location. CC looks for skills in `.claude/skills/<name>/SKILL.md` (project-scoped) or `~/.claude/skills/<name>/SKILL.md` (personal).

**What's unclear:** CONTEXT.md says `skills/vibe-phase/` — this appears to be a distribution directory (the file users copy), not the actual installation path.

**Recommendation:** The deliverable is a file at `skills/vibe-phase/SKILL.md` in the repo for distribution, with documentation instructing users to copy it to `.claude/skills/vibe-phase/SKILL.md` in their project or `~/.claude/skills/vibe-phase/SKILL.md` for personal use. The SKIL-03 requirement ("installable as a single file") is satisfied by a one-liner copy command.

---

## Validation Architecture

nyquist_validation is enabled (config.json: `"nyquist_validation": true`).

### Test Framework

| Property | Value |
|----------|-------|
| Framework | cargo nextest (existing, Phase 1) |
| Config file | `.cargo/nextest.toml` (existing) |
| Quick run command | `cargo nextest run -p vibe-mcp -p vibe-ipc -p vibe-daemon --test e2e_daemon` |
| Full suite command | `cargo nextest run` |

### Phase Requirements → Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| DAEM-04 | vibe-mcp binary starts, connects to daemon, responds to tools/list with 4 tools | e2e | `cargo nextest run -p vibe-mcp --test e2e_mcp` | ❌ Wave 0 |
| DAEM-04 | phase_start tool call returns Ack within 5s | e2e | `cargo nextest run -p vibe-mcp --test e2e_mcp::phase_start_returns_ack` | ❌ Wave 0 |
| DAEM-04 | request_compact returns CompactRequestId UUID immediately | e2e | `cargo nextest run -p vibe-mcp --test e2e_mcp::request_compact_returns_id` | ❌ Wave 0 |
| DAEM-04 | session_state returns Snapshot (not Error) when session exists | e2e | `cargo nextest run -p vibe-mcp --test e2e_mcp::session_state_returns_snapshot` | ❌ Wave 0 |
| METR-08 | After phase_start, SessionSnapshot.metrics.current_phase_id is set | unit | `cargo nextest run -p vibe-daemon --lib session::tests::phase_start_sets_current_phase` | ❌ Wave 0 |
| METR-08 | --dump output includes current_phase field | e2e | `cargo nextest run -p vibe-daemon --test e2e_daemon::dump_shows_current_phase` | ❌ Wave 0 |
| SKIL-01/02/03 | SKILL.md file exists and passes YAML frontmatter parse | smoke | `python3 -c "import yaml; yaml.safe_load(open('skills/vibe-phase/SKILL.md').read().split('---')[1])"` | ❌ Wave 0 |
| DAEM-04 | vibe-ipc: RegisterMcpClient, PhaseStart, PhaseComplete, RequestCompact, GetSnapshot roundtrip | unit | `cargo nextest run -p vibe-ipc --lib tests` | ❌ Wave 0 (extend existing) |

### Sampling Rate

- **Per task commit:** `cargo nextest run -p vibe-ipc && cargo nextest run -p vibe-daemon --lib`
- **Per wave merge:** `cargo nextest run`
- **Phase gate:** Full suite green before `/gsd:verify-work`

### Wave 0 Gaps

- [ ] `crates/vibe-mcp/` — new crate scaffold with Cargo.toml, src/main.rs, src/server.rs, src/uds_client.rs
- [ ] `crates/vibe-mcp/tests/e2e_mcp.rs` — covers DAEM-04 (all 4 tools)
- [ ] `crates/vibe-daemon/tests/e2e_daemon.rs` — extend with `dump_shows_current_phase` test (covers METR-08)
- [ ] `crates/vibe-daemon/src/session.rs` — extend `#[cfg(test)]` block with `phase_start_sets_current_phase`
- [ ] `skills/vibe-phase/SKILL.md` — covers SKIL-01/02/03

---

## Sources

### Primary (HIGH confidence)
- `docs.rs/rmcp/latest` — rmcp 1.5.0 features, ServerHandler API, transport-io
- `github.com/modelcontextprotocol/rust-sdk` counter.rs example — shared state pattern, #[tool_router], #[tool_handler] macros
- `code.claude.com/docs/en/skills` — authoritative CC skill directory structure, SKILL.md frontmatter fields, ${CLAUDE_SESSION_ID} substitution scope, auto-loading behavior
- `code.claude.com/docs/en/hooks` — confirmed: no CLAUDE_SESSION_ID env var for hooks or child processes
- Phase 1 codebase (`crates/vibe-ipc/`, `crates/vibe-daemon/`) — exact types, framing, existing patterns
- `~/.claude.json` inspection — confirmed mcpServers is under `projects.<path>.mcpServers`, not settings.json

### Secondary (MEDIUM confidence)
- `github.com/anthropics/claude-code/issues/25642` — CLAUDE_SESSION_ID is a feature request, open/labeled duplicate as of Feb 2026
- `github.com/anthropics/claude-code/issues/24477` — mcpServers in settings.json is silently ignored
- `shuttle.dev/blog/2025/07/18/how-to-build-a-stdio-mcp-server-in-rust` — rmcp 0.3 API (older but confirms macro pattern)
- `rup12.net/posts/write-your-mcps-in-rust/` — rmcp 0.11 API, CallToolResult pattern
- `scottspence.com/posts/configuring-mcp-tools-in-claude-code` — ~/.claude.json format verified

### Tertiary (LOW confidence)
- WebSearch summary: "CLAUDE_CODE_SESSION_ID propagated to subprocesses in commands/" — from gist source, marked internal/hidden, could not independently verify this is set for MCP stdio children specifically

---

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — rmcp 1.5.0 confirmed current; all workspace deps verified from Cargo.toml
- Architecture: HIGH — UDS proxy pattern validated against Phase 1 code; rmcp macro pattern confirmed from official SDK examples
- CC registration format: HIGH — inspected ~/.claude.json directly; confirmed mcpServers location
- CC skill format: HIGH — fetched official docs directly; frontmatter fields verified
- Session ID situation: MEDIUM — multiple sources confirm no env var; feature request open; two alternatives viable
- Pitfalls: HIGH — direct source verification for mcpServers location, tool_router field name, schemars version

**Research date:** 2026-04-21
**Valid until:** 2026-05-21 (rmcp is fast-moving but 1.x stable; CC skill convention unlikely to change)
