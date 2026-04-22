# Phase 2: MCP Server + vibe-phase Skill - Context

**Gathered:** 2026-04-21
**Status:** Ready for planning
**Source:** /gsd:list-phase-assumptions session with user corrections

<domain>
## Phase Boundary

Phase 2 adds active phase-signaling to the vibe-copilot stack. The daemon (Phase 1) is passive — it only observes via hooks and JSONL. Phase 2 makes Claude an active participant: it can call MCP tools to signal phase boundaries, request compaction, and query session state.

Two deliverables:
1. `vibe-mcp` — a stateless MCP stdio server binary that proxies tool calls to the daemon over UDS
2. `skills/vibe-phase/` — a single markdown skill file that teaches Claude when and how to call the phase tools

Phase 2 does NOT ship the HUD (Phase 3), does NOT trigger actual compact logic (Phase 4), and does NOT produce signed binaries (Phase 6).

</domain>

<decisions>
## Implementation Decisions

### Binary Architecture (LOCKED)
- `vibe-mcp` is a **separate binary** from the daemon in Phase 2
- It is stateless — all state lives in the daemon
- CC registers it in `~/.claude/settings.json` as an MCP stdio server
- Phase 6 merges `vibe-mcp` and the daemon into a single multi-mode binary; Phase 2 keeps them separate
- **Why:** stdio server model requires a process CC can spawn; daemon is long-running background process — they are different process topologies in v1

### Session ID Registration (LOCKED)
- CC does NOT set a `CLAUDE_SESSION_ID` env var for MCP stdio child processes — confirmed non-existent
- `vibe-mcp` receives `--session-id <uuid>` as a CLI argument at registration time (Option A)
- Registration: `claude mcp add -s user vibe-phase -- /path/to/vibe-mcp --session-id <id>`
- First message over UDS is a `RegisterMcpClient { session_id }` handshake using the CLI-provided UUID
- Daemon routes all subsequent tool calls from that connection by connection identity
- **Why:** Option A is architecturally cleanest — connection-time registration still works, avoids nil UUID ambiguity with multiple concurrent CC sessions

### `request_compact` Semantics (LOCKED)
- Returns a request ID immediately (UUID or similar)
- Does NOT trigger any compact logic
- Does NOT call any CC hook
- Does NOT set timers or wait for anything
- Does NOT interact with the compact orchestrator (Phase 4's job)
- Stores a pending-compact record in the daemon's session state only
- **Why:** Phase 4 owns all compact orchestration; Phase 2 just needs to accept and acknowledge the request

### `phase_complete` Semantics (LOCKED)
- Captures `{ phase_id, summary, next_steps }` payload and stores it in daemon session state
- Does NOT trigger compact
- Does NOT inject any prompts
- Available for Phase 4 to read when it is built
- **Why:** Same separation — Phase 4 is the consumer; Phase 2 just needs the capture path in place

### MCP Tool Set (LOCKED — from success criteria)
Four tools, all implemented in `vibe-mcp` and backed by the daemon:
- `phase_start(phase_id, description, expected_steps)` → daemon records current phase; `--dump` shows it immediately
- `phase_complete(phase_id, summary, next_steps)` → daemon captures payload; returns ack
- `request_compact()` → daemon stores pending-compact record; returns request_id immediately
- `session_state()` → daemon returns current `SessionSnapshot`; returns immediately

### IPC Extension (LOCKED)
- Add `RegisterMcpClient { session_id: Uuid }` to `DaemonRequest` in `vibe-ipc`
- Add `PhaseStart { phase_id: String, description: String, expected_steps: u32 }` to `DaemonRequest`
- Add `PhaseComplete { phase_id: String, summary: String, next_steps: String }` to `DaemonRequest`
- Add `RequestCompact` to `DaemonRequest` → returns `CompactRequestId` (UUID string)
- `session_state` reuses existing `DaemonRequest::SubscribeDump` or a new `GetSnapshot { session_id }` — TBD by researcher
- Add `current_phase_id`, `current_phase_name` fields to `vibe_core::Metrics` (METR-08)

### Phase State in Session (LOCKED)
- Daemon tracks `current_phase_id: Option<String>` and `current_phase_name: Option<String>` per session
- `--dump` output already shows `active_tool`, add `current_phase` alongside it
- No persistent phase log needed in Phase 2 (Phase 4 owns the audit log)

### `vibe-phase` Skill (LOCKED)
- Single file: `skills/vibe-phase/SKILL.md` (or `.md` — follow CC skill convention)
- Self-contained markdown — no build step, no toolchain required
- Teaches Claude: when to call `phase_start`, when to call `phase_complete`, what to pass
- Sensible defaults: call `phase_start` at the beginning of a clearly scoped unit of work; call `phase_complete` when that unit is done and verifiable
- Does NOT prescribe specific phase_id formats — user's discretion

### Claude's Discretion
- Exact wire format for `RegisterMcpClient` response from daemon (Ack is fine)
- Whether `session_state` reuses `SubscribeDump` semantics or gets its own variant
- Internal connection-map structure in daemon (HashMap<connection_id, session_id>)
- Ring-buffer / snapshot strategy for `session_state` response latency
- Exact `SKILL.md` wording — researcher should look at existing CC skill conventions
- Whether `request_compact` pending records use a VecDeque or simple Option in session state
- rmcp crate version — researcher must verify current stable API

</decisions>

<specifics>
## Specific References

- Phase 1 IPC: `crates/vibe-ipc/src/lib.rs` — `DaemonRequest`, `DaemonResponse`, `HookPayload`
- Phase 1 core types: `crates/vibe-core/src/lib.rs` — `SessionSnapshot`, `Metrics`, `ActiveTool`
- Daemon socket: `~/.vibe-copilot/daemon.sock` (via `daemon_socket_fs_path()` in `vibe-daemon`)
- Prior art noted in PROJECT.md: `rmcp` crate for MCP Rust server
- CC MCP registration: `mcpServers` lives in `~/.claude.json` (NOT `~/.claude/settings.json` — silently ignored there, GH #24477)
- Register with: `claude mcp add -s user vibe-phase -- /path/to/vibe-mcp --session-id <id>`
- No CLAUDE_SESSION_ID env var exists for MCP stdio processes; session ID is passed as CLI arg
- Phase 1 success criteria 3: `--dump` already shows active_tool, active agent — phase display extends this

</specifics>

<deferred>
## Deferred Ideas

- HUD displaying current phase (Phase 3)
- Compact orchestrator consuming `phase_complete` and `request_compact` (Phase 4)
- Audit log of phase events (Phase 4 owns `compacts.jsonl`)
- Phase history persistence (in-memory only in Phase 2)
- Multi-session MCP clients (v1: one CC session → one MCP client per daemon socket connection)
- Merging `vibe-mcp` and daemon into single binary (Phase 6)
- OS-native notifications (v2)

</deferred>

---

*Phase: 02-mcp-server-vibe-phase-skill*
*Context gathered: 2026-04-21 via /gsd:list-phase-assumptions discussion*
