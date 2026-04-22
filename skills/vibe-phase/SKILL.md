---
name: vibe-phase
description: |
  Phase boundary signaling for vibe-copilot. Call phase_start at the beginning of a
  clearly scoped unit of work (new feature, refactor, well-specified task). Call
  phase_complete when that unit is done and verifiable. Use whenever starting a new
  implementation phase, completing a logical chunk of work, or finishing a feature
  with clear success criteria. Enables the daemon to track progress and trigger
  compaction at clean boundaries.
---

# vibe-phase — Phase Boundary Signaling

You have access to vibe-copilot MCP tools for signaling phase boundaries. Use them so
the daemon can track progress and trigger compaction at clean points.

## When to call phase_start

Call `phase_start` at the beginning of any clearly scoped unit of work:

- Starting implementation of a new feature or component
- Beginning a refactor with a defined scope
- Starting work on a well-specified task from a plan
- Opening a new debugging investigation with known scope

Do NOT call `phase_start` for trivial changes (single-line fixes, typo corrections) or
when the scope is genuinely unclear.

## When to call phase_complete

Call `phase_complete` when the phase is verifiably done:

- All planned changes are implemented and tests pass
- The feature is functional and reviewable
- You have a clear summary of what was accomplished and what comes next

Do NOT call `phase_complete` if work is incomplete or tests are failing.

## Tool signatures

**phase_start(phase_id, description, expected_steps)**
- `phase_id`: Short unique identifier (e.g. "auth-middleware", "refactor-session-store", "fix-token-leak")
- `description`: One sentence describing what this phase accomplishes
- `expected_steps`: Approximate number of discrete implementation steps (1–20)

**phase_complete(phase_id, summary, next_steps)**
- `phase_id`: Same identifier used in phase_start
- `summary`: What was accomplished (2–4 sentences)
- `next_steps`: What comes next (brief comma-separated list or sentences)

**request_compact()**
- No parameters. Returns a request_id immediately.
- Call when context is filling and you are at a good stopping point.
- Does not trigger compaction immediately — signals intent to the daemon.

**session_state()**
- No parameters. Returns current session snapshot (metrics, phase info).
- Use to check current session health or verify phase was recorded.

## Examples

Starting work on auth middleware:
```
phase_start("auth-jwt", "Add JWT validation middleware to all API routes", 5)
```

Completing that phase:
```
phase_complete("auth-jwt", "Implemented JWT middleware with token rotation. All 12 auth tests pass. Middleware applied to /api/* routes.", "Add rate limiting, write integration tests for token expiry edge cases")
```

Checking session health:
```
session_state()
```

## Installation

Copy this file to one of:
- `.claude/skills/vibe-phase/SKILL.md` — project-scoped (this project only)
- `~/.claude/skills/vibe-phase/SKILL.md` — personal (all projects)

The daemon must also be registered:
```bash
claude mcp add -s user vibe-phase -- /path/to/vibe-mcp --session-id <your-session-uuid>
```

Note: `--session-id` is required because Claude Code does not pass `CLAUDE_SESSION_ID`
as an environment variable to MCP stdio servers (open GH issue #25642). The session UUID
must be provided at registration time.
