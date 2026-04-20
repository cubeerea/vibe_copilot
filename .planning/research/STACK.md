# Technology Stack

**Project:** Vibe Copilot — Rust daemon + Tauri v2 HUD companion for Claude Code
**Researched:** 2026-04-19
**Overall confidence:** MEDIUM-HIGH (versions verified against crates.io/docs; some overlay patterns have known limitations)

---

## Overview

The stack is split across three concerns:

1. **Rust daemon** — long-running background process. Owns the socket per session, hosts the MCP stdio server (spawned as child per CC session), tails JSONL session logs, receives hook webhooks over HTTP, parses code with tree-sitter, and serves state to the HUD.
2. **Tauri v2 HUD** — menubar-first desktop app with three window modes (tray icon, dockable sidebar, transparent click-through overlay). Connects to the daemon over an IPC transport to read live state.
3. **IPC between them** — a cross-platform "local socket" (UDS on Unix, named pipes on Windows) speaking length-prefixed JSON or JSON-RPC, plus Tauri's built-in invoke/event bus for frontend ↔ Tauri-Rust.

Guiding principle: **one Rust workspace, multiple crates.** The daemon must be usable as a standalone binary (`cargo install`, Homebrew) without Tauri, and the Tauri app should not embed the daemon — it launches it as a detached process or connects to an already-running one. This keeps the "headless CLI power user" path first-class and avoids coupling HUD lifecycle to daemon lifecycle.

---

## Core Libraries

### Rust Daemon — Runtime & Async

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `tokio` | `1.40+` (use workspace-pinned latest `1.x`) | Async runtime | De facto standard; rmcp, axum, linemux, interprocess-tokio all require it. Use `features = ["full"]` in the daemon crate, narrower features in libs. **HIGH** |
| `tokio-util` | `0.7+` | Codec utilities (length-prefixed framing for IPC) | Provides `LengthDelimitedCodec` which we'll use for the HUD↔daemon wire format. **HIGH** |
| `futures` | `0.3+` | Stream/sink combinators | Needed wherever `tokio::sync` isn't enough; pairs with tokio-util codecs. **HIGH** |

### Rust Daemon — MCP Server

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `rmcp` | `1.3.x` (latest as of Mar 2026; currently stabilizing, pin exact minor) | MCP protocol server | Official `modelcontextprotocol/rust-sdk` crate. Supports stdio transport via `(tokio::io::stdin(), tokio::io::stdout())` and macros for declarative tool definitions. Used by ~4.7M downloads. **HIGH** |
| `schemars` | `0.8+` | JSON schema generation for tool params | rmcp uses schemars under the hood for tool argument schemas; pin to match rmcp's requirement. **HIGH** |

**Critical rmcp warning (HIGH confidence):** When running as a stdio MCP server, stdout is the protocol channel. **Never use `println!`/`dbg!`** — route all logs to stderr via `tracing` + `tracing-subscriber` with stderr writer. A single stray print corrupts JSON-RPC and disconnects the client.

**Version note:** rmcp's 0.x → 1.x transition happened in early 2026. Pin to `1.3.x` (latest stable) or higher; do not rely on 0.16-era examples found in older blog posts.

### Rust Daemon — HTTP Hook Receiver

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `axum` | `0.7+` | HTTP server for Claude Code hooks | Built by the Tokio team on top of `hyper`; minimal, type-safe extractors, Tower middleware. Actix-web is ~10-15% faster at extreme throughput but we're handling maybe 10 req/s per session — Axum's ergonomics win. Smaller dep graph than Actix. **HIGH** |
| `tower-http` | `0.5+` | Middleware (timeout, trace, body limit) | Pairs with axum; get request logging + payload limits for free. **HIGH** |
| `hyper` | `1.x` (transitive) | HTTP engine | Pulled in by axum; don't depend directly unless customizing. **HIGH** |

Bind to `127.0.0.1:<ephemeral>` and write the chosen port to `~/.vibe-copilot/sessions/<session_id>.port` so CC hooks know where to POST. Do not expose on `0.0.0.0`.

### Rust Daemon — IPC (HUD ↔ Daemon)

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `interprocess` | `2.4.2` | Cross-platform local sockets | Single API that transparently uses UDS on macOS/Linux and named pipes on Windows. Enable `features = ["tokio"]`. Actively maintained (2.4.2 is recent). Chosen over `parity-tokio-ipc` (less maintained) and raw `tokio::net::UnixListener` (Windows-hostile). **HIGH** |

**Per-session socket path:**
- macOS/Linux: `~/.vibe-copilot/sessions/<session_id>.sock` (UDS)
- Windows: `\\.\pipe\vibe-copilot-<session_id>` (named pipe — interprocess handles path translation)

**Wire format:** length-delimited JSON using `tokio_util::codec::LengthDelimitedCodec` + `serde_json`. Avoid JSON-RPC overhead here — this is a private bus between our own processes. Define request/response/event enums in a shared `vibe-ipc` crate consumed by both daemon and Tauri Rust side.

### Rust Daemon — File Watching & JSONL Tailing

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `notify` | `6.1+` (v7 if stable) | Cross-platform filesystem events | Industry standard — used by Alacritty, cargo-watch, Deno. Handles macOS FSEvents, Linux inotify, Windows ReadDirectoryChangesW. **HIGH** |
| `linemux` | `0.3+` | Async line-buffered tailing | Built on `notify`; multiplexes multiple files, handles rotation and non-existent files. Exactly what we need to tail CC's `~/.claude/projects/*/sessions/*.jsonl`. **MEDIUM-HIGH** (maintained but lower-traffic; fall back to rolling own thin wrapper over `notify` + `tokio::fs` if blocker encountered) |
| `serde_json` | `1.0+` | JSON parsing per line | Default choice. **HIGH** |

**Rejected:** `simd-json` — marginal wins on large payloads, but CC JSONL lines are small (typically <8KB) where `serde_json` is actually 1.6x faster per benchmarks. Adds x86 SIMD complexity and bigger dep tree. Only revisit if JSONL parse shows up in flamegraphs.

### Rust Daemon — AST-Aware Pruning

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `tree-sitter` | `0.22+` | Parser runtime | Upstream Rust bindings to tree-sitter C library. Incremental parsing (<1ms edits) is what makes "AST-aware" feasible for large files. **HIGH** |
| `tree-sitter-rust` | `0.23+` | Rust grammar | Per-language crate; bundled at compile time. **HIGH** |
| `tree-sitter-javascript` | `0.23+` | JS/JSX grammar | **HIGH** |
| `tree-sitter-typescript` | `0.23+` | TS/TSX grammar | **HIGH** |
| `tree-sitter-python` | `0.23+` | Python grammar | **HIGH** |
| `tree-sitter-go` | `0.23+` | Go grammar | **HIGH** |

Start with 5 grammars (Rust/TS/JS/Py/Go) — that covers the vast majority of CC sessions. Add more behind a `languages-extra` cargo feature. Use `parser.set_language(&lang)` to swap grammars per file extension. Grammar selection by extension lives in a separate `vibe-ast` crate.

**Rejected:** `syntastica` (meta-parser collection) — brings in too many grammars at once and adds a layer we don't need. Direct `tree-sitter-*` crates give exact control over compile time and binary size.

**Rejected:** `rust-sitter` — it's for *defining your own grammar* in Rust. Wrong use case; we're parsing existing languages.

**Prior art:** Aider's `repomap` uses tree-sitter the same way — query for definitions/references, rank by PageRank, select top-N. Steal their `.scm` queries wherever licensing allows (Apache-2.0).

### Rust Daemon — Serialization & Data Types

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `serde` | `1.0+` | Derive-based (de)serialization | Universal. Enable `features = ["derive"]`. **HIGH** |
| `serde_json` | `1.0+` | JSON backend | **HIGH** |
| `uuid` | `1.x` | Session IDs | `features = ["v4", "serde"]`. **HIGH** |
| `chrono` | `0.4+` (or `jiff` `0.1+` if team prefers modern API) | Timestamps | `chrono` is the safe default; `jiff` is newer and ergonomic but less ecosystem reach. Pick `chrono` for v1. **HIGH** |

### Rust Daemon — Logging & Observability

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `tracing` | `0.1` (current API) | Structured logging facade | Standard for async Rust; span-aware (great for tracing hook → MCP call → compact flow). **HIGH** |
| `tracing-subscriber` | `0.3+` | Log formatter/filter | Configure **stderr-only** output (critical for stdio MCP). Use `fmt` layer with `env-filter` feature. **HIGH** |
| `tracing-appender` | `0.2+` | Non-blocking file logger | Write structured logs to `~/.vibe-copilot/logs/daemon.log` with daily rotation. **HIGH** |

Skip OpenTelemetry for v1 — this is a local single-user daemon, not a distributed service. Revisit if telemetry opt-in is requested later.

### Rust Daemon — Error Handling

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `thiserror` | `1.0+` | Typed errors in libraries | Use in `vibe-core`, `vibe-ast`, `vibe-ipc` crates. **HIGH** |
| `anyhow` | `1.0+` | Ergonomic errors in binary | Use in the daemon's `main.rs` and top-level orchestration only. **HIGH** |

### Rust Daemon — CLI

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `clap` | `4.5+` | CLI argument parsing | Derive-macro API; standard choice. Needed for `vibe-copilot daemon`, `vibe-copilot status`, subcommands. **HIGH** |

### Rust Daemon — Config & Paths

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `directories` | `5.0+` | XDG / platform-native config paths | `~/.vibe-copilot/` on Unix, `%APPDATA%\vibe-copilot\` on Windows. Handled for you. **HIGH** |
| `toml` | `0.8+` | Config file format | Human-editable, first-class Rust ecosystem support. Use for `~/.vibe-copilot/config.toml`. **HIGH** |

---

### Tauri HUD — Application Framework

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `tauri` | `2.10.x` (latest stable, Mar 2026) | Desktop app framework | Only realistic choice meeting the constraints: native menubar on macOS, system tray on Linux/Windows, tiny binary (~8MB vs Electron's 120MB), Rust backend. **HIGH** |
| `tauri-build` | `2.x` (matched) | Build script helpers | Required. **HIGH** |
| `tauri-plugin-shell` | `2.x` | Spawn/manage daemon process (if sidecar pattern used) | Use only for debugging/sidecar dev mode — production should have daemon installed independently. **HIGH** |
| `tauri-plugin-autostart` | `2.x` | Launch HUD at login | Standard UX for menubar apps. **HIGH** |
| `tauri-plugin-positioner` | `2.x` | Snap HUD windows to screen edges / tray | Essential for "dockable sidebar" mode. **HIGH** |
| `tauri-plugin-global-shortcut` | `2.x` | Show/hide HUD hotkey | Power users expect `Cmd+Shift+V` style toggles. **MEDIUM** |
| `tauri-plugin-single-instance` | `2.x` | Prevent multiple HUD instances per-session | Each CC session gets one HUD; enforce via lock file + single-instance plugin. **HIGH** |

**Required Cargo features on `tauri` dependency:** `["tray-icon", "macos-private-api"]`. The `tray-icon` feature was renamed from `system-tray` in v2. `macos-private-api` unlocks transparent window + vibrancy APIs.

**Tauri IPC between frontend and Tauri Rust:** use the built-in `invoke` for request/response and `emit`/`listen` for events. Don't reinvent. The Tauri Rust side then forwards relevant calls/events across the `interprocess` socket to the daemon.

### Tauri HUD — Frontend Framework: **Svelte 5 + SvelteKit (static adapter)**

| Technology | Version | Purpose | Why |
|---|---|---|---|
| `svelte` | `5.x` (runes) | UI framework | **Svelte wins here over React.** Bundle-size-sensitive HUD — Svelte ships no runtime (1.6KB gzipped vs React's 42KB); Tauri-bundled React apps are consistently 5-10x larger. Svelte 5's rune-based reactivity is ideal for fine-grained live-updating panels (tokens/min, context gauge) where every render matters. **HIGH** |
| `@sveltejs/kit` | `2.x` | Meta-framework | Use the `@sveltejs/adapter-static` to output a plain SPA for Tauri's webview (no SSR). Standard Tauri + SvelteKit pattern. **HIGH** |
| `@sveltejs/adapter-static` | `3.x` | Static site generation | Required for Tauri. **HIGH** |
| `vite` | `5.x` | Dev server / bundler | Tauri scaffolds with Vite; stay on the default. **HIGH** |
| `typescript` | `5.5+` | Type safety for IPC contracts | Generate TS types from the Rust `vibe-ipc` types via `ts-rs` crate in the workspace. **HIGH** |
| `tailwindcss` | `4.x` | Styling | Fast, small, utility-first; no runtime. **HIGH** |

**Why not React:** bundle size is the dominant constraint for an always-visible HUD; React's ecosystem advantage (which is real) doesn't pay off here — we have ~8 small panels, not a complex app. No need for React Query, Redux, or shadcn.

**Why not SolidJS:** comparable perf to Svelte but smaller ecosystem in Tauri starter templates. Svelte's Tauri tooling is more battle-tested.

**Why not plain HTML/CSS/JS:** live-updating bars/sparklines benefit from reactive primitives; skipping a framework saves 1-2ms startup at the cost of much worse DX.

### Tauri HUD — Visualization (small footprint only)

| Technology | Version | Purpose | Why |
|---|---|---|---|
| Inline SVG + Svelte | — | Sparklines, gauges, bars | **Prefer hand-rolled SVG over chart libs.** HUD data is trivial (1-2 line sparkline per panel, a couple bars). Adding `chart.js` or `d3` would dwarf the rest of the bundle. **HIGH** |

### Tauri HUD — Alert Sounds

| Technology | Version | Purpose | Why |
|---|---|---|---|
| HTML5 `<audio>` + bundled WAVs | — | Configurable sound alerts | Simplest path; works in all Tauri webviews. No need for `rodio` or Rust-side audio. Ship 3-4 short WAV presets in `src-tauri/sounds/`. **HIGH** |

---

## Build Tooling

### Workspace Layout (Cargo workspace, flat layout)

```
vibe-copilot/
├── Cargo.toml                 # Virtual workspace manifest (no [package])
├── Cargo.lock
├── crates/
│   ├── vibe-core/             # Shared types, session model, config (lib)
│   ├── vibe-ipc/              # IPC protocol: request/response/event enums (lib, depended on by daemon AND src-tauri)
│   ├── vibe-ast/              # tree-sitter pruning logic (lib)
│   ├── vibe-mcp/              # MCP tool definitions using rmcp (lib)
│   ├── vibe-hooks/            # Axum hook receiver (lib)
│   ├── vibe-daemon/           # Daemon binary — composes the above (bin)
│   └── vibe-cli/              # `vibe-copilot` CLI: daemon control, status (bin)
├── src-tauri/                 # Tauri v2 app — its own crate (bin), depends on vibe-ipc, vibe-core
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── src/
└── ui/                        # SvelteKit frontend
    ├── package.json
    ├── svelte.config.js
    └── src/
```

**Rationale (HIGH confidence):**
- **Virtual root manifest** (no `[package]` at root) — matches `matklad`'s recommendation for medium Rust projects. Keeps `cargo <cmd>` behavior predictable across the workspace.
- **Flat `crates/` layout** — same as rust-analyzer, ripgrep, tokio. Scales to dozens of crates without nesting pain.
- **`vibe-ipc` as shared crate** — daemon and Tauri backend both depend on it so protocol changes are compile-time-checked across the IPC boundary.
- **Tauri's `src-tauri/` stays in the repo root** — it's where the Tauri CLI expects to find things; don't fight the tooling.
- **`ui/` separate from `src-tauri/`** — SvelteKit tooling owns that tree; `tauri.conf.json` points `frontendDist` at `ui/build`.

### Shared Workspace Dependencies (Cargo.toml `[workspace.dependencies]`)

Pin once, inherit with `dep = { workspace = true }` in each crate. This prevents version drift and cuts build times.

### Tauri Build / Bundling

| Tool | Purpose | Why |
|---|---|---|
| `@tauri-apps/cli` (v2) | `tauri dev`, `tauri build` | Canonical build driver. |
| `tauri bundle` targets | `.app`, `.dmg`, `.msi`, `.AppImage`, `.deb` | Tauri's built-in bundler covers all required platforms. |

### Code Signing & Notarization

| Platform | Tool | Notes |
|---|---|---|
| macOS | Apple Developer ID + `notarytool` via Tauri's `signing` config | Required for Gatekeeper-friendly distribution. Store cert in GH Actions secret. |
| Windows | EV code-signing cert + `signtool` | SmartScreen demands EV for quiet install. Azure Trusted Signing is a cheaper alternative in 2026. |
| Linux | GPG-sign `.deb` / `.AppImage` | Optional but expected for Homebrew / AUR users. |

### Cross-Compilation

| Target | Host | Tool |
|---|---|---|
| macOS arm64 + x86_64 | macOS runner (GH Actions `macos-14`) | `cargo build --target aarch64-apple-darwin` + `x86_64-apple-darwin`, then `lipo` for universal binary (optional) |
| Linux x86_64 | Ubuntu runner | Standard `cargo build`; link against older glibc via `ubuntu-22.04` runner for compatibility |
| Windows x86_64 | Windows runner | Standard MSVC toolchain |

Use separate GH Actions jobs per target — `cross` is unnecessary and Tauri bundling generally doesn't cross-compile cleanly.

### Release Automation

| Tool | Purpose | Why |
|---|---|---|
| `cargo-release` | Version bump + tag | Standard Rust release tool. |
| `tauri-action` (GH Action) | Build & upload per-platform artifacts | Maintained by Tauri team; handles the whole matrix. |
| GitHub Releases | Artifact hosting | Required per project constraints. |
| Homebrew tap (private repo) | Distribution | Tap repo gets a Ruby formula auto-updated by a workflow on each release. |
| `cargo install vibe-copilot` | CLI-only install path | Publish `vibe-cli` crate; power users skip the HUD. |

### Dev Experience

| Tool | Purpose |
|---|---|
| `cargo-watch` | Auto-rebuild daemon on changes |
| `cargo-nextest` | Faster test runner |
| `cargo-deny` | License + advisory + duplicate-version checks in CI |
| `cargo-dist` | (Consider) unified release matrix — alternative to hand-rolled GH Actions |
| `pnpm` | Frontend package manager (faster than npm, better monorepo support) |
| `prettier` + `eslint` | Frontend lint/format |

---

## Alternatives Considered

| Category | Recommended | Alternative | Why Not |
|---|---|---|---|
| Web framework (daemon) | `axum` | `actix-web` | 10-15% faster but heavier dep tree; we handle <100 req/s. Axum's Tower ecosystem is cleaner for the webhook middleware we'll add. |
| Web framework (daemon) | `axum` | `rocket` | Slower release cadence, less popular in 2026. |
| Web framework (daemon) | `axum` | `warp` | Archived-ish; community moved to axum. |
| IPC | `interprocess 2.x` | `parity-tokio-ipc` | Less active maintenance; older Tokio support. |
| IPC | `interprocess 2.x` | Raw `tokio::net::UnixListener` + `tokio::net::windows::named_pipe` | Forces us to write two code paths and maintain them. Interprocess already solved this. |
| IPC | `interprocess 2.x` | gRPC (tonic) | Way overkill for local IPC. Extra complexity, extra binary size, no benefit on loopback. |
| IPC | `interprocess 2.x` | WebSocket over loopback TCP | Works but TCP introduces firewall prompts on Windows/macOS and needs port management. UDS/pipes are the correct tool. |
| JSON | `serde_json` | `simd-json` | Faster on large docs only; slower on small docs (our case). x86-SIMD-only complicates aarch64 builds. |
| JSON | `serde_json` | `sonic-rs` | Less mature ecosystem; the gain doesn't matter at our volume. |
| MCP server | `rmcp` | `mcp-rust-sdk` (third-party) | `rmcp` is the official SDK. No reason to diverge. |
| AST | direct `tree-sitter-*` | `syntastica` | Aggregates grammars we don't need; larger binary. |
| AST | direct `tree-sitter-*` | `rust-sitter` | Wrong tool — it generates parsers for your own languages. |
| AST | direct `tree-sitter-*` | `ra_ap_*` (rust-analyzer as library) | Rust-only; we need multi-language. |
| File watching | `notify` + `linemux` | inotify direct | Not cross-platform. |
| Frontend | Svelte 5 | React 18/19 | React bundle overhead wasteful for a HUD. Consider only if team strongly prefers React. |
| Frontend | Svelte 5 | SolidJS | Comparable perf; Svelte has more Tauri tooling momentum. |
| Frontend | Svelte 5 | Vue 3 | Bigger runtime than Svelte; no ecosystem win for our use case. |
| Desktop shell | Tauri v2 | Electron | 15x bigger binaries; violates "small Rust binary" constraint. |
| Desktop shell | Tauri v2 | Wails (Go) | Wrong language; forces a second runtime beside the Rust daemon. |
| Desktop shell | Tauri v2 | egui / iced (pure Rust) | No native menubar abstraction; transparent overlay story weaker than Tauri; would have to rebuild a lot of browser-provided UI primitives. |
| Timestamps | `chrono` | `jiff` | `jiff` is nicer API but smaller ecosystem; switch later if pain emerges. |
| Telemetry | skip for v1 | OpenTelemetry | Overkill for local single-user daemon. |

---

## Anti-Recommendations (do NOT use)

1. **`println!` / `dbg!` in the MCP server.** Stdout is the JSON-RPC channel. All logging must go to stderr. Enforce with a lint or `#[deny(clippy::print_stdout)]` on the `vibe-mcp` crate. **CRITICAL**
2. **Electron / NW.js.** Violates the small-binary constraint and the Rust-native integration story.
3. **Packaging the daemon inside Tauri as a sidecar in production.** Couples lifecycles, hurts the CLI-only install path, makes `cargo install` awkward. Use sidecar *only* for local dev convenience — gate it behind a `tauri dev` branch.
4. **Shared mutable state via `Arc<Mutex<...>>` across async tasks for hot paths.** Use `tokio::sync::watch` or `broadcast` for state-fan-out (HUD subscriptions) and `RwLock` sparingly. `Mutex` across awaits is a common perf and deadlock trap.
5. **Tokio's raw `UnixListener` directly.** Forces forking code paths for Windows. Use `interprocess`.
6. **`tokio::spawn` without `JoinSet` for dynamic tasks (per-session work).** Leaks tasks on shutdown. Use `JoinSet` and `CancellationToken` from `tokio-util`.
7. **Parsing JSONL with `BufReader::lines()` on blocking `std::fs::File`.** Blocks the runtime. Use `linemux` (tokio-native).
8. **Global tree-sitter parser instances.** Parsers are `!Send`. Either parse in a `spawn_blocking` context or keep per-task parsers behind a pool.
9. **Serializing tree-sitter `Node`s across the IPC boundary.** They hold lifetime-bound references. Project to owned data (paths, byte ranges, name strings) before sending to the HUD.
10. **Using `reqwest` in the daemon.** You don't need an HTTP client — you need an HTTP *server*. Don't pull in the client cruft.
11. **Writing MCP tool schemas by hand.** Use `rmcp`'s derive macros + `schemars`.
12. **Using CSS transitions for the tokens/min meter or sparkline updates** — they debounce render updates at odd frame rates and can mask jitter. Use direct DOM writes driven by Svelte runes, or `requestAnimationFrame` loops for the sparkline.

---

## Installation

### Core daemon dependencies (`crates/vibe-daemon/Cargo.toml` — abbreviated)

```toml
[dependencies]
tokio = { workspace = true, features = ["full"] }
tokio-util = { workspace = true, features = ["codec"] }
axum = { workspace = true }
tower-http = { workspace = true, features = ["trace", "timeout", "limit"] }
rmcp = { workspace = true, features = ["server", "transport-io", "macros"] }
interprocess = { workspace = true, features = ["tokio"] }
notify = { workspace = true }
linemux = { workspace = true }
tree-sitter = { workspace = true }
tree-sitter-rust = { workspace = true }
tree-sitter-javascript = { workspace = true }
tree-sitter-typescript = { workspace = true }
tree-sitter-python = { workspace = true }
tree-sitter-go = { workspace = true }
serde = { workspace = true, features = ["derive"] }
serde_json = { workspace = true }
tracing = { workspace = true }
tracing-subscriber = { workspace = true, features = ["env-filter", "fmt"] }
tracing-appender = { workspace = true }
thiserror = { workspace = true }
anyhow = { workspace = true }
clap = { workspace = true, features = ["derive"] }
directories = { workspace = true }
toml = { workspace = true }
uuid = { workspace = true, features = ["v4", "serde"] }
chrono = { workspace = true, features = ["serde"] }

# Internal crates
vibe-core = { path = "../vibe-core" }
vibe-ipc = { path = "../vibe-ipc" }
vibe-ast = { path = "../vibe-ast" }
vibe-mcp = { path = "../vibe-mcp" }
vibe-hooks = { path = "../vibe-hooks" }
```

### Tauri app (`src-tauri/Cargo.toml` — abbreviated)

```toml
[dependencies]
tauri = { version = "2", features = ["tray-icon", "macos-private-api"] }
tauri-plugin-shell = "2"
tauri-plugin-autostart = "2"
tauri-plugin-positioner = "2"
tauri-plugin-global-shortcut = "2"
tauri-plugin-single-instance = "2"
tokio = { workspace = true, features = ["rt-multi-thread", "macros"] }
interprocess = { workspace = true, features = ["tokio"] }
serde = { workspace = true, features = ["derive"] }
serde_json = { workspace = true }

vibe-core = { path = "../crates/vibe-core" }
vibe-ipc = { path = "../crates/vibe-ipc" }

[build-dependencies]
tauri-build = { version = "2", features = [] }
```

### Frontend (`ui/package.json` — abbreviated)

```json
{
  "devDependencies": {
    "@sveltejs/adapter-static": "^3.0.0",
    "@sveltejs/kit": "^2.5.0",
    "@sveltejs/vite-plugin-svelte": "^3.1.0",
    "@tauri-apps/cli": "^2.0.0",
    "@tauri-apps/api": "^2.0.0",
    "svelte": "^5.0.0",
    "typescript": "^5.5.0",
    "vite": "^5.4.0",
    "tailwindcss": "^4.0.0"
  }
}
```

### Bootstrap commands

```bash
# Rust workspace scaffold
cargo new --bin vibe-copilot
cd vibe-copilot
# ... set up virtual workspace manifest, add crates/

# Tauri app + SvelteKit frontend
pnpm create tauri-app  # pick: svelte (ts), pnpm
# Then rewire to the workspace layout above.

# Dev loop
pnpm tauri dev        # HUD + dev daemon sidecar
cargo run -p vibe-daemon   # daemon in isolation (preferred dev path)
```

---

## Cross-Platform Considerations

| Concern | macOS | Linux | Windows |
|---|---|---|---|
| IPC path | `~/.vibe-copilot/sessions/<id>.sock` (UDS) | Same (UDS) | `\\.\pipe\vibe-copilot-<id>` (named pipe) — interprocess abstracts |
| Menubar / tray | First-class NSStatusItem via Tauri | StatusNotifierItem (AppIndicator) — **some Linux DEs have flaky tray support (GNOME by default, no tray)**. Ship `gnome-shell-extension-appindicator` as recommended dep in docs. | First-class via Shell_NotifyIcon |
| Transparent click-through window | `set_ignore_cursor_events(true)` via tao; works well on macOS. For HUD overlay, also set `NSWindow.level` to floating via `macos-private-api`. | X11/Wayland variable; Wayland compositors sometimes ignore click-through. Test on GNOME + KDE + Hyprland. **MEDIUM confidence on Wayland** | `set_ignore_cursor_events(true)` works but has known flicker bugs (tauri#11461). Test carefully. |
| Dock icon hiding | `ActivationPolicy::Accessory` via `tauri::ActivationPolicy` | `skip_taskbar(true)` on window builder | `skip_taskbar(true)` |
| Autostart at login | LaunchAgent plist (handled by `tauri-plugin-autostart`) | `.desktop` in autostart dir | Registry Run key |
| Signed binaries | Developer ID + notarytool | GPG-signed packages | EV code-signing |
| Webview engine | WKWebView | WebKitGTK | WebView2 (Chromium) |

**Known overlay limitation (MEDIUM confidence):** Tauri doesn't expose per-region click-through hit-testing. If the HUD needs "UI panels block clicks, empty space passes through," implement a cursor-position poll loop (~60Hz) that toggles `set_ignore_cursor_events` based on hover. This pattern is documented by other Tauri overlay projects in 2026. Acceptable for v1; file upstream issue to track.

**Webview version skew:** WebView2 on Windows auto-updates but some enterprise machines pin old versions — gracefully degrade if CSS `backdrop-filter` or modern features are missing.

---

## Confidence Summary per Component

| Component | Confidence | Notes |
|---|---|---|
| `tokio`, `axum`, `serde_json`, `tracing`, `clap`, `notify` | **HIGH** | Well-established, verified on docs.rs |
| `rmcp` (1.3.x) | **HIGH** | Version verified; API stabilizing fast — pin exact minor, reverify before starting Phase 2 |
| `interprocess` 2.4.2 with tokio feature | **HIGH** | Verified on docs.rs; battle-tested Windows pipe fallback |
| Tauri v2 tray + transparent window | **HIGH** for tray / **MEDIUM** for click-through overlay | Overlay requires cursor-position polling workaround |
| `tree-sitter` + per-language crates | **HIGH** | Proven pattern (aider, Zed, Helix) |
| `linemux` for JSONL tail | **MEDIUM-HIGH** | Less popular but correct; worst case rewrite a 200-line wrapper over `notify` |
| Svelte 5 + SvelteKit + Tauri v2 | **HIGH** | Official Tauri template; community tooling mature |
| Workspace layout | **HIGH** | Follows rust-analyzer / matklad's recommendation |
| Code signing + cross-platform release matrix | **MEDIUM-HIGH** | Known territory, but signing is always fiddly per platform |

---

## Open Questions

1. **rmcp stability.** The 0.x → 1.x jump happened in early 2026. Re-verify `rmcp` API during Phase 2 before building tool surface; pin exact version. If breaking changes land mid-milestone, vendor a thin adapter layer inside `vibe-mcp` to isolate.
2. **Linux tray support on GNOME.** Default GNOME hides StatusNotifierItem. Do we ship docs for the AppIndicator extension, or accept GNOME users must use sidebar/overlay mode? Recommend: docs + sidebar mode as fallback.
3. **Wayland click-through reliability.** Needs empirical testing on GNOME-Wayland, KDE-Wayland, Hyprland. May need to fall back to sidebar mode on Wayland compositors that reject click-through.
4. **JSONL schema stability.** CC's session JSONL format is undocumented. If Anthropic changes it, our tailer breaks. Build a schema validator at the `linemux` boundary and log-and-skip unknown line types rather than crash.
5. **Daemon auto-update.** Out of scope for v1, but packaging decision (Homebrew/cargo install/signed bundle) interacts with how we surface "new version available" in the HUD. Punt to Phase 5.
6. **`jiff` vs `chrono`.** If the team likes modern date APIs, `jiff` is tempting; but `chrono` is everywhere in the ecosystem. Defer decision — not a blocking choice.
7. **Sidecar for dev only vs runtime spawn.** Confirm during Phase 1 prototype that Tauri-detected-daemon-running + auto-launch-if-not pattern feels good. Alternative: require `vibe-copilot daemon start` as a first-run step documented in README.
8. **`ts-rs` vs `specta` for Rust→TS type generation.** Both are viable in 2026. Pick during Phase 2 when the first IPC message types are defined.

---

## Sources

- [rmcp crate on docs.rs](https://docs.rs/rmcp) — version and stdio transport API (HIGH)
- [modelcontextprotocol/rust-sdk GitHub](https://github.com/modelcontextprotocol/rust-sdk) — official Rust MCP SDK, recommended stdio usage pattern (HIGH)
- [Tauri v2 System Tray docs](https://v2.tauri.app/learn/system-tray/) — TrayIconBuilder API, tray-icon feature rename (HIGH)
- [Tauri v2 Window Customization](https://v2.tauri.app/learn/window-customization/) — transparent windows, macos-private-api (HIGH)
- [Tauri v2 Sidecar docs](https://v2.tauri.app/develop/sidecar/) — embedding external binaries (HIGH)
- [Tauri v2 IPC docs](https://v2.tauri.app/concept/inter-process-communication/) — invoke/emit/listen model (HIGH)
- [Tauri 2.0 Stable Release announcement](https://v2.tauri.app/blog/tauri-20/) — IPC rewrite, raw payloads, system-tray → tray-icon rename (HIGH)
- [interprocess crate docs](https://docs.rs/interprocess) — cross-platform local sockets, tokio feature (HIGH)
- [tokio docs — tokio::net::windows::named_pipe / tokio::net::unix](https://docs.rs/tokio/latest/tokio/net/) — platform primitives (HIGH)
- [linemux GitHub](https://github.com/jmagnuson/linemux) — async multiplexed tailing over notify (MEDIUM-HIGH)
- [notify crate](https://crates.io/crates/notify) — cross-platform FS events (HIGH)
- [tree-sitter crate](https://crates.io/crates/tree-sitter) — parser runtime (HIGH)
- [Axum vs Actix comparison 2026 (Reintech)](https://reintech.io/blog/axum-vs-actix-web-vs-rocket-rust-framework-comparison-2026) — framework choice rationale (MEDIUM)
- [Tauri vs Electron 2026 bundle sizes (PkgPulse)](https://www.pkgpulse.com/blog/electron-vs-tauri-2026) — 8MB vs 120MB datapoint (MEDIUM)
- [Svelte vs React in Tauri (StudyRaid)](https://app.studyraid.com/en/read/8393/231488/choosing-a-frontend-framework-react-vue-svelte) — frontend framework tradeoffs (MEDIUM)
- [matklad — Large Rust Workspaces](https://matklad.github.io/2021/08/22/large-rust-workspaces.html) — workspace layout best practices (HIGH)
- [Cargo Workspaces — The Rust Book](https://doc.rust-lang.org/book/ch14-03-cargo-workspaces.html) — official reference (HIGH)
- [tao set_ignore_cursor_events issue #184](https://github.com/tauri-apps/tao/issues/184) — click-through implementation status (MEDIUM)
- [Tauri click-through feature request #13070](https://github.com/tauri-apps/tauri/issues/13070) — per-region hit-testing limitation (MEDIUM)
- [Why I Chose Tauri v2 for a Desktop Overlay in 2026 (Manasight)](https://blog.manasight.gg/why-i-chose-tauri-v2-for-a-desktop-overlay/) — real-world overlay lessons, cursor-polling workaround (MEDIUM)
- [tracing + OpenTelemetry in Rust 2026 (OneUptime)](https://oneuptime.com/blog/post/2026-01-07-rust-tracing-structured-logs/view) — current tracing practices (MEDIUM)
- [serde_json vs simd-json benchmarks (AnnikaCodes)](https://github.com/AnnikaCodes/rust-json-parsing-benchmarks) — small-object performance datapoint (MEDIUM)
