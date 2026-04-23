# Phase 3: Tauri HUD + Memory Graph - Research

**Researched:** 2026-04-22
**Domain:** Tauri v2 desktop HUD (system tray, window modes, alerts), Svelte 5 + Svelte Flow graph panel, daemon IPC integration
**Confidence:** HIGH (Tauri v2 core APIs, window-vibrancy, positioner, store plugin); MEDIUM (overlay mode workaround, sparkline choice); LOW (audio autoplay in bundled app)

---

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| HUD-01 | Menubar icon mode: usage % + alert dot; click expands full dashboard | TrayIconBuilder + TrayIcon::set_title (macOS shows text); on_tray_icon_event shows/hides window |
| HUD-02 | Dockable sidebar mode: snaps to screen edge, persistent panel | tauri-plugin-positioner Position::LeftCenter / RightCenter + set_size to fill height; window-state plugin persists |
| HUD-03 | Transparent overlay mode: semi-transparent, click-through when idle, opaque on alert | set_ignore_cursor_events(true/false); transparent + decorations:false + alwaysOnTop; known bug: tauri#13415 DMG transparency broken — fallback: frameless + vibrancy |
| HUD-04 | Dashboard panels: session bar, weekly bar, context window %, sparkline, skill/agent, MCP tool, phase | Svelte 5 $state + Tauri Channel API streaming SessionSnapshot; sparkline-svelte for tokens/min |
| HUD-05 | API mode $ total + burn-rate panel (api_mode=true only) | tauri-plugin-store reads api_mode; METR-05: token count × model pricing config (hardcoded table in vibe-core) |
| HUD-06 | User switches display modes from HUD settings | tauri-plugin-store persists display_mode; Rust command applies window reconfiguration on mode change |
| METR-05 | Running $ cost (API mode only): token count × model pricing config | New field on Metrics: cost_usd: Option<f64>; pricing table in vibe-core keyed by model string |
| VIZ-01 | Memory graph panel: phases as clusters, artifact files as nodes, edges between phases | @xyflow/svelte 1.5.x; parent nodes = phase clusters; child nodes = .md files; read graph.json from daemon (Phase 4 builds it) — Phase 3 reads .planning/phases/*/ directly via Tauri fs plugin |
| VIZ-02 | Clicking a node opens file content in inline viewer | Svelte Flow onNodeClick → show drawer/panel with file text; tauri-plugin-fs read_text_file |
| VIZ-03 | Current active phase highlighted in graph | current_phase_id from SessionSnapshot → add CSS class "active" to matching parent node |
| ALRT-01 | Flash amber at 80%, pulsing red at 90% (session usage) | CSS @keyframes flash-amber / pulse-red; $derived from SessionSnapshot; applies to root element or panel |
| ALRT-02 | Flash + color shift when weekly rate-limit reaches 80%/90% | Same CSS system as ALRT-01, applied to weekly bar panel |
| ALRT-03 | Informational indicator at 50% context window (no flash, no auto-action) | Amber dot / badge in context window panel; no animation |
| ALRT-04 | Chime at 80%, sharper tone at 90%; user-selectable sound file | Web Audio API AudioContext + fetch bundled .ogg assets; mute state in $state |
| ALRT-05 | Mute sound alerts per-session without disabling visual alerts | $state muted = false; persisted to tauri-plugin-store per-session key |
| ALRT-06 | Configure $ cost alert thresholds (API mode only) | tauri-plugin-store persists cost_alert_usd_80: f64, cost_alert_usd_90: f64 |
</phase_requirements>

---

## Summary

Phase 3 is the product-visible milestone: it ships the Tauri desktop HUD that turns the daemon's live metrics into something a user actually sees. There are three interlocking build surfaces: (1) the **vibe-hud Tauri crate** — a new Rust + Svelte binary added to the workspace; (2) the **Tauri window layer** — system tray, three display modes (menubar, sidebar, overlay), persistent positioning, vibrancy blur; and (3) the **Svelte 5 frontend** — dashboard panels consuming daemon snapshots via IPC, alert animations, the Svelte Flow memory graph panel, and inline `.md` file viewer.

The biggest known risk is the transparent overlay mode. Tauri issue #13415 (open as of April 2026, affecting 2.5.1+) confirms that `.transparent(true)` loses effect in bundled macOS DMG. No workaround is confirmed. The fallback — frameless opaque window with `window-vibrancy` `NSVisualEffectMaterial::HudWindow` blur — is well-documented and supported on macOS 10.10+. Phase 3 must ship with vibrancy blur as the primary fallback and mark overlay mode as "best-effort, test in production DMG".

The memory graph panel reads `.planning/phases/*/` directly from the filesystem via `tauri-plugin-fs` in Phase 3. The daemon's `graph.json` (MEM-01..04) belongs to Phase 4. Phase 3 builds the graph from raw artifact file discovery — a simpler but sufficient implementation that avoids blocking on Phase 4's file-watcher infrastructure.

**Primary recommendation:** Use Tauri 2.10.x + Svelte 5 + Vite + @xyflow/svelte 1.5.x + tauri-plugin-store + tauri-plugin-positioner + tauri-plugin-window-state + window-vibrancy 0.6+. Stream daemon snapshots over Tauri Channel API every 500ms. Use CSS `@keyframes` for all alerts — no external animation library needed.

---

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| tauri | 2.10.x | App framework, window management, IPC, tray | Locked decision from Phase 0 |
| tauri-build | 2.x (match tauri) | Build script code generation | Required by every Tauri binary |
| @tauri-apps/api | 2.x | JS bindings for window, events, invoke | Official JS layer |
| Svelte | 5.x | Frontend framework (Runes-mode reactivity) | Smallest bundle, compile-time reactivity, no VDOM overhead in desktop context |
| Vite | 6.x | Frontend bundler for Svelte | Standard Tauri + Svelte scaffold; `devUrl` + `beforeDevCommand` in tauri.conf.json |
| @xyflow/svelte | 1.5.x | Phase-flow graph visualization | MIT, Svelte 5 native, subflows for clusters, custom node components |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| tauri-plugin-store | 2.x | Persist user settings (display_mode, mute, cost thresholds) | All settings that survive restarts |
| tauri-plugin-positioner | 2.3.x | Snap window to screen edges for sidebar mode | Use Position::LeftCenter / RightCenter for sidebar snap |
| tauri-plugin-window-state | 2.4.x | Save/restore window position and size across launches | Sidebar and overlay modes |
| window-vibrancy | 0.6+ | macOS vibrancy blur on frameless window (overlay fallback) | Primary fallback when transparent DMG bug hits |
| sparkline-svelte | latest | Tiny inline line chart for tokens/min rolling window | Reactive, zero-dependency, SVG output |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| @xyflow/svelte | D3.js force graph | D3 is imperative and requires significant custom code for Svelte integration; Svelte Flow ships interaction, zoom, pan, subflows out of the box |
| sparkline-svelte | MUI X Sparkline | MUI pulls in Material UI as peer dep — unacceptable bundle size for a menubar app |
| tauri-plugin-store | Custom TOML config file | Plugin handles file I/O, change listeners, and JSON serialization automatically |
| CSS @keyframes | Framer Motion / animate.css | External animation libs add bundle weight; CSS keyframes are sufficient for flash + pulse |
| Web Audio API | tauri-plugin-native-audio | tauri-plugin-native-audio targets mobile (Android/iOS); Web Audio API is built into the WebView and handles desktop chime playback |

**Installation (Rust side):**
```bash
cargo add tauri --features tray-icon
cargo add tauri-build --build
cargo add tauri-plugin-store
cargo add tauri-plugin-positioner --features tray-icon
cargo add tauri-plugin-window-state
cargo add window-vibrancy
```

**Installation (frontend):**
```bash
npm install @tauri-apps/api @tauri-apps/plugin-store @tauri-apps/plugin-positioner @tauri-apps/plugin-window-state @xyflow/svelte sparkline-svelte
npm install -D vite @sveltejs/vite-plugin-svelte svelte
```

---

## Architecture Patterns

### Recommended Project Structure

The `vibe-hud` crate lives alongside the existing crates, with a frontend subdirectory:

```
crates/vibe-hud/
├── Cargo.toml              # tauri binary + workspace deps
├── build.rs                # tauri_build::build()
├── src/
│   ├── main.rs             # tauri::Builder setup
│   ├── commands.rs         # #[tauri::command] fns (get_snapshot, set_display_mode, read_artifact_file)
│   ├── tray.rs             # TrayIconBuilder + update loop
│   ├── window_modes.rs     # apply_menubar / apply_sidebar / apply_overlay
│   ├── daemon_client.rs    # UDS client: SubscribeDump polling loop
│   └── pricing.rs          # model → $/token table (METR-05)
├── ui/                     # Svelte + Vite frontend
│   ├── package.json
│   ├── vite.config.ts
│   ├── src/
│   │   ├── app.svelte      # root component, display_mode switch
│   │   ├── store.svelte.ts # $state snapshot, derived alerts
│   │   ├── Dashboard.svelte
│   │   ├── panels/
│   │   │   ├── SessionBar.svelte
│   │   │   ├── WeeklyBar.svelte
│   │   │   ├── ContextBar.svelte
│   │   │   ├── Sparkline.svelte
│   │   │   ├── PhaseLabel.svelte
│   │   │   ├── ToolInFlight.svelte
│   │   │   └── CostPanel.svelte     # api_mode only
│   │   ├── graph/
│   │   │   ├── MemoryGraph.svelte   # @xyflow/svelte wrapper
│   │   │   ├── PhaseNode.svelte     # parent cluster node
│   │   │   ├── ArtifactNode.svelte  # child file node
│   │   │   └── ArtifactViewer.svelte
│   │   └── alerts/
│   │       ├── alert.css           # @keyframes flash-amber, pulse-red
│   │       └── audio.ts            # Web Audio API chime helpers
│   └── tauri-src/ → ../src         # symlink (or vite alias)
└── tauri.conf.json         # window, tray, bundle config
```

### Pattern 1: Daemon Snapshot Streaming via Tauri Channel

The HUD needs live metrics. The correct Tauri v2 pattern for ordered high-throughput streaming is the Channel API, not the event system.

**What:** Rust side opens UDS connection to daemon, calls `SubscribeDump`, receives `DaemonResponse::Snapshot` frames on a 500ms interval, emits each over a Tauri Channel to the Svelte frontend.

**When to use:** Continuous metric updates where ordering and delivery guarantees matter (vs. fire-and-forget events for alerts).

```rust
// Source: https://v2.tauri.app/develop/calling-frontend/
#[tauri::command]
async fn subscribe_metrics(
    channel: tauri::ipc::Channel<SessionSnapshot>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    tauri::async_runtime::spawn(async move {
        let mut client = DaemonClient::connect().await.unwrap();
        client.send(DaemonRequest::SubscribeDump { session_id: ... }).await.unwrap();
        loop {
            match client.recv().await {
                Ok(DaemonResponse::Snapshot(snap)) => {
                    let _ = channel.send(*snap);
                }
                _ => tokio::time::sleep(Duration::from_millis(500)).await,
            }
        }
    });
    Ok(())
}
```

Frontend (Svelte 5):
```typescript
// Source: https://v2.tauri.app/develop/calling-frontend/
import { invoke, Channel } from '@tauri-apps/api/core';

const channel = new Channel<SessionSnapshot>();
channel.onmessage = (snap) => { snapshot = snap; };
await invoke('subscribe_metrics', { channel });
```

### Pattern 2: System Tray with Dynamic Usage % Display

**What:** Menubar icon shows the app is running; `set_title` updates a text label beside the icon (macOS-only feature — use `set_tooltip` as fallback on Windows/Linux).

**When to use:** Menubar mode is the default display mode (HUD-01).

```rust
// Source: https://docs.rs/tauri/2.10.2/tauri/tray/struct.TrayIcon.html
// TrayIcon::set_title — macOS shows text in menu bar; unsupported on Windows
// TrayIcon::set_tooltip — tooltip on hover; unsupported on Linux

fn update_tray_text(tray: &TrayIcon, pct: f32) {
    let label = format!("{:.0}%", pct);
    let _ = tray.set_title(Some(&label));     // macOS: shows in menubar
    let _ = tray.set_tooltip(Some(&label));   // Windows: hover tooltip
}
```

Left-click on tray icon shows/hides the HUD window:
```rust
TrayIconBuilder::new()
    .icon(app.default_window_icon().unwrap().clone())
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            let app = tray.app_handle();
            if let Some(win) = app.get_webview_window("hud") {
                if win.is_visible().unwrap_or(false) {
                    let _ = win.hide();
                } else {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
        }
    })
    .build(app)?;
```

### Pattern 3: Three Display Modes

**Menubar (default):** Window is a popup anchored to the tray icon. No decorations, `skip_taskbar: true`. Show on tray click, hide on focus-loss.

**Sidebar:** Frameless window snapped to left/right screen edge via `tauri-plugin-positioner`. Full-height, fixed width (~300px). `always_on_top: false`, persistent via `window-state` plugin.

```rust
// Source: https://v2.tauri.app/plugin/positioner/
use tauri_plugin_positioner::{WindowExt, Position};
window.move_window(Position::LeftCenter)?;
```

**Overlay:** `transparent: true`, `decorations: false`, `always_on_top: true`. Idle state: `window.set_ignore_cursor_events(true)` — clicks pass through. Alert state: `window.set_ignore_cursor_events(false)` — window is interactive.

**CRITICAL KNOWN BUG:** `transparent: true` loses effect in bundled macOS DMG (tauri#13415, open as of April 2026, no confirmed fix). **Fallback plan:** Ship overlay mode as `decorations: false` + `window-vibrancy` `NSVisualEffectMaterial::HudWindow`. This gives frosted-glass appearance without requiring true transparency:

```rust
// Source: https://github.com/tauri-apps/window-vibrancy/blob/dev/README.md
#[cfg(target_os = "macos")]
window_vibrancy::apply_vibrancy(
    &window,
    window_vibrancy::NSVisualEffectMaterial::HudWindow,
    None,
    None,
).expect("apply_vibrancy failed");
```

`tauri.conf.json` must include `"macOSPrivateApi": true` for vibrancy to work.

### Pattern 4: Alert System — CSS + Web Audio API

**Visual alerts:** Pure CSS `@keyframes` applied to a root class on the HUD element. No JS animation library.

```css
/* Source: MDN Web Audio API, CSS Animations spec */
@keyframes flash-amber {
  0%, 100% { background-color: transparent; }
  50%       { background-color: rgba(251, 191, 36, 0.3); }
}
@keyframes pulse-red {
  0%, 100% { background-color: rgba(239, 68, 68, 0.2); }
  50%       { background-color: rgba(239, 68, 68, 0.6); }
}
.alert-80 { animation: flash-amber 1s ease-in-out 3; }
.alert-90 { animation: pulse-red 0.8s ease-in-out infinite; }
```

**Audio alerts:** Web Audio API. Tauri's WebView includes the Web Audio API — no plugin needed for desktop. Bundle `.ogg` sound files as Tauri assets.

```typescript
// Source: https://webaudio.github.io/web-audio-api/
async function playChime(type: 'amber' | 'red') {
  const ctx = new AudioContext();
  const response = await fetch(type === 'amber' ? '/assets/chime_amber.ogg' : '/assets/chime_red.ogg');
  const buffer = await ctx.decodeAudioData(await response.arrayBuffer());
  const source = ctx.createBufferSource();
  source.buffer = buffer;
  source.connect(ctx.destination);
  source.start();
}
```

**PITFALL:** Browsers (including Tauri's WebView) block `AudioContext` creation before user interaction. Workaround: create `AudioContext` lazily on first user interaction (tray click opens window = user interaction), then keep it alive.

### Pattern 5: Memory Graph Panel — Svelte Flow with Phase Clusters

**What:** Scan `.planning/phases/*/` for `.md` files using `tauri-plugin-fs`. Build graph data (parent nodes = phases, child nodes = artifact files). Render with `@xyflow/svelte`.

**File discovery via Tauri fs plugin:**
```typescript
// Source: https://v2.tauri.app/plugin/fs/
import { readDir, readTextFile, BaseDirectory } from '@tauri-apps/plugin-fs';

async function discoverArtifacts(planningDir: string): Promise<GraphData> {
  const phases = await readDir(`${planningDir}/phases`, { recursive: false });
  // build nodes/edges from dir listing
}
```

**Svelte Flow subflows (clusters) for phases:**
```typescript
// Source: https://svelteflow.dev/ — subflows are supported natively
// A node with `type: 'group'` and child nodes set `parentId` to group node id
const nodes: Node[] = [
  { id: 'phase-01', type: 'phaseGroup', position: { x: 0, y: 0 }, data: { label: 'Phase 1' }, style: 'width: 300px; height: 200px;' },
  { id: 'art-01-research', parentId: 'phase-01', type: 'artifact', position: { x: 20, y: 50 }, data: { path: '...', label: '01-RESEARCH.md' } },
];
```

**Highlight active phase:**
```svelte
<!-- ArtifactNode.svelte -->
<script>
  let { data, id } = $props();
  // snapshot comes from global $state store
  let isActive = $derived(snapshot.metrics.current_phase_id === id.replace('phase-', ''));
</script>
<div class:active={isActive}>...</div>
```

**Inline artifact viewer:** On node click, invoke a Tauri command that reads the file and returns its text content. Display in a drawer/panel overlay within the HUD window.

### Anti-Patterns to Avoid

- **Polling from the frontend via `invoke` loop:** Use Channel API for streaming instead; polling adds per-invocation IPC overhead.
- **`tokio::spawn` inside Tauri event listeners:** Use `tauri::async_runtime::spawn` — Tauri owns the Tokio runtime; `tokio::spawn` without `#[tokio::main]` panics with "no reactor running".
- **Creating the Tauri window with `transparent: true` and expecting it to work in DMG:** Test in production bundle early. Ship vibrancy fallback from day one.
- **`TrayIcon::set_title` on Windows:** `set_title` is unsupported on Windows. Use `set_tooltip` as the cross-platform option, and `set_title` only in a `#[cfg(target_os = "macos")]` block.
- **Storing entire `.md` file content in the graph JSON:** Load file content lazily on node click, not at graph-build time.
- **Creating `AudioContext` at module load time:** Will throw `NotAllowedError` before user interaction. Create on first tray-click event.

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Window position persistence | Custom TOML read/write on close | tauri-plugin-window-state | Handles multi-monitor, resize events, restoration timing |
| Screen edge snapping | Manual monitor size query + set_position math | tauri-plugin-positioner | Accounts for taskbar offsets, multi-monitor coordinates, tray geometry |
| Key-value settings persistence | Custom serde_json to disk | tauri-plugin-store | Thread-safe, handles flush, migration, change events |
| Node-edge graph UI | D3 force simulation from scratch | @xyflow/svelte | Zoom, pan, drag, subflows, custom nodes — all pre-built |
| Sparkline chart | SVG path math | sparkline-svelte | Reactive, handles empty data, zero deps |
| macOS vibrancy | Raw `NSVisualEffectView` via objc crate | window-vibrancy | Platform-abstracted, Tauri window handle aware |

**Key insight:** Tauri's plugin ecosystem (positioner, store, window-state) directly solves every "remember where the window was" and "snap to edge" problem. Hand-rolling any of these requires unsafe platform API calls and multi-monitor edge case handling that has already been solved.

---

## Common Pitfalls

### Pitfall 1: Transparent Overlay Loses Transparency in Bundled DMG (tauri#13415)
**What goes wrong:** Window shows as opaque white background after `tauri build --bundles dmg`, even though `transparent: true` is set and it works in `tauri dev`.
**Why it happens:** macOS private API for transparency is stripped or not activated correctly in the bundle pipeline. Issue is open, no confirmed fix as of April 2026.
**How to avoid:** Build overlay mode on top of `window-vibrancy` blur rather than true transparency. Test in production DMG on every wave that touches overlay mode, not just in dev mode.
**Warning signs:** Works in `tauri dev`, fails in `.app` bundle.

### Pitfall 2: `tokio::spawn` Panic in Tauri Listeners
**What goes wrong:** Using `tokio::spawn` inside a `window.on_window_event` or tray event handler panics: "there is no reactor running, must be called from the context of a Tokio 1.x runtime".
**Why it happens:** Tauri owns the Tokio runtime. Event handlers may not run inside the Tokio context.
**How to avoid:** Always use `tauri::async_runtime::spawn` for background tasks spawned from Tauri callbacks.
**Warning signs:** Works in unit tests with `#[tokio::test]`, panics at runtime in app.

### Pitfall 3: AudioContext Blocked Before User Interaction
**What goes wrong:** Alert chime never plays on the first alert; console shows `NotAllowedError: The AudioContext was not allowed to start`.
**Why it happens:** WebView (like browsers) blocks `AudioContext` creation until user gesture.
**How to avoid:** Create `AudioContext` lazily inside the tray-click handler (which IS a user gesture). Store the context instance in module scope after first creation.
**Warning signs:** Audio works after manually clicking in the window, but not on first alert.

### Pitfall 4: `TrayIcon::set_title` Cross-Platform Mismatch
**What goes wrong:** Windows build ignores `set_title` call silently; tooltip shows nothing on Linux.
**Why it happens:** `set_title` is macOS-only; `set_tooltip` is unsupported on Linux.
**How to avoid:** Guard with `#[cfg(target_os = "macos")]` for `set_title`, use `set_tooltip` for Windows, accept no live tray text on Linux (icon only).
**Warning signs:** No compilation error — silent no-op on unsupported platforms.

### Pitfall 5: Svelte Flow Parent/Child Node Coordinate System
**What goes wrong:** Artifact nodes inside a phase cluster appear at unexpected screen positions.
**Why it happens:** Child nodes with `parentId` use coordinates **relative to the parent node's origin**, not absolute canvas coordinates.
**How to avoid:** Set child node `position` as offset from parent's top-left corner, not from the canvas origin.
**Warning signs:** Nodes visually "jump" or render outside their parent cluster.

### Pitfall 6: vibe-hud Tauri Crate in Cargo Workspace
**What goes wrong:** `tauri-build` conflicts with workspace `edition` or `resolver` settings; or `src-tauri` layout expectations don't match `crates/vibe-hud`.
**Why it happens:** Tauri's `create-tauri-app` scaffold assumes `src-tauri/` layout. Adding Tauri to an existing workspace requires manual tauri.conf.json path configuration.
**How to avoid:** In `tauri.conf.json`, set `build.frontendDist` to the relative path of the compiled Svelte output. Add `"tauri"` to the `identifier` field. `build.rs` only needs `tauri_build::build()` — no special workspace handling.

---

## Code Examples

### Tauri Window Configuration (tauri.conf.json for menubar default)
```json
// Source: https://v2.tauri.app/reference/config/
{
  "productName": "vibe-copilot",
  "identifier": "dev.vibecopilot.hud",
  "build": {
    "frontendDist": "../ui/dist",
    "devUrl": "http://localhost:5173",
    "beforeDevCommand": "npm run dev",
    "beforeBuildCommand": "npm run build"
  },
  "app": {
    "macOSPrivateApi": true,
    "trayIcon": {
      "iconPath": "icons/tray.png",
      "iconAsTemplate": true
    },
    "windows": [{
      "label": "hud",
      "title": "Vibe Copilot",
      "width": 360,
      "height": 480,
      "decorations": false,
      "transparent": true,
      "skipTaskbar": true,
      "alwaysOnTop": false,
      "visible": false
    }]
  }
}
```

### Tauri Cargo.toml for vibe-hud
```toml
[package]
name = "vibe-hud"
version.workspace = true
edition.workspace = true
license.workspace = true

[[bin]]
name = "vibe-hud"
path = "src/main.rs"

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = ["tray-icon"] }
tauri-plugin-store = "2"
tauri-plugin-positioner = { version = "2", features = ["tray-icon"] }
tauri-plugin-window-state = "2"
window-vibrancy = "0.6"
vibe-core = { workspace = true }
vibe-ipc = { workspace = true }
tokio = { workspace = true }
tokio-util = { workspace = true }
interprocess = { workspace = true }
serde = { workspace = true }
serde_json = { workspace = true }
uuid = { workspace = true }
anyhow = { workspace = true }
tracing = { workspace = true }
tracing-subscriber = { workspace = true }
```

### METR-05: Cost Computation (pricing table in vibe-core)
```rust
// Model pricing: per million tokens (input, output) as of April 2026
// Source: https://platform.claude.com/docs/en/about-claude/pricing
pub fn cost_usd(model: &str, input_tokens: u64, output_tokens: u64) -> f64 {
    let (input_per_m, output_per_m) = match model {
        m if m.contains("haiku") => (1.0, 5.0),
        m if m.contains("sonnet") => (3.0, 15.0),
        m if m.contains("opus") => (15.0, 75.0),
        _ => (3.0, 15.0), // default to sonnet pricing
    };
    (input_tokens as f64 / 1_000_000.0) * input_per_m
        + (output_tokens as f64 / 1_000_000.0) * output_per_m
}
```

Add to `Metrics` in `vibe-core`:
```rust
pub cost_usd: Option<f64>, // METR-05: None when api_mode=false
```

### Svelte 5 Reactive Alert State
```typescript
// Source: https://svelte.dev/blog/runes
// store.svelte.ts
let snapshot = $state<SessionSnapshot | null>(null);

const sessionPct = $derived(snapshot?.metrics.session_usage_pct ?? 0);
const alertLevel = $derived(
  sessionPct >= 90 ? 'critical' :
  sessionPct >= 80 ? 'warning' : 'normal'
);
```

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Tauri v1 system tray (separate crate) | Tauri v2 `tray-icon` feature built in | Tauri 2.0 GA | No separate `tray-icon` crate dependency needed |
| Svelte stores (`writable`, `readable`) | Svelte 5 Runes (`$state`, `$derived`, `$effect`) | Svelte 5 (Sept 2024) | More explicit, fine-grained reactivity; stores still work but are less idiomatic |
| window-vibrancy 0.4 (Tauri v1) | window-vibrancy 0.6+ (Tauri v2) | window-vibrancy 0.5+ | API unchanged; v0.4 is incompatible with Tauri v2 Window handle |
| React Flow | @xyflow/svelte 1.x (Svelte 5 native) | xyflow 1.0 (2024) | Svelte Flow 1.0 rewrote from ground up for Svelte 5; full feature parity with React Flow |
| Tauri Channel via `tauri::command` | Tauri Channel API (`tauri::ipc::Channel<T>`) | Tauri 2.0 | Type-safe ordered streaming; supersedes manual event.emit loops for high-frequency data |

**Deprecated/outdated:**
- `window.emit()` for streaming metrics: works but lacks ordering guarantees and type safety; Channel API is the correct primitive for this
- `tokio::main` in Tauri binary: Tauri owns the runtime; remove `#[tokio::main]`, use `tauri::async_runtime::spawn` for async tasks

---

## Open Questions

1. **Overlay mode transparency in production DMG**
   - What we know: tauri#13415 is open, affects 2.5.1+, no confirmed fix
   - What's unclear: Whether the issue is fixed in 2.10.x (the current stable)
   - Recommendation: Wave 0 must include a manual smoke test: build DMG, verify transparency in `.app`. If broken, overlay mode ships with vibrancy fallback only.

2. **`SubscribeDump` multi-session routing**
   - What we know: `SubscribeDump { session_id }` requires a session_id. The HUD process starts independently of CC sessions.
   - What's unclear: How does the HUD know which session to subscribe to when multiple CC sessions might be active?
   - Recommendation: For Phase 3 (single-session v1), the HUD subscribes to the most recently active session. Daemon should expose a `GetLatestSession` variant, or HUD polls `GetSnapshot` (which exists) and picks the most recent `t_ms`. Multi-session aggregate view is deferred to v2.

3. **Svelte Flow subflow vs flat graph for memory panel**
   - What we know: Svelte Flow 1.5.x supports subflows (child nodes with `parentId`) natively
   - What's unclear: Whether subflow performance is acceptable for 30-50 nodes (5 phases × ~10 artifacts each)
   - Recommendation: Subflows are the correct semantic model. At 50 nodes, performance is not a concern. Use them.

4. **Audio file bundling in Tauri**
   - What we know: Tauri bundles static assets in `frontendDist`; Web Audio API can fetch from relative URLs
   - What's unclear: Whether bundled audio assets are accessible via relative URLs in production `.app` bundle
   - Recommendation: Use Tauri's asset protocol (`asset://localhost/...`) for bundled audio files. Alternatively, embed chimes as base64 Data URIs in the TypeScript source to avoid asset path resolution entirely.

---

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust: cargo test + nextest (existing); Frontend: Vitest (Wave 0 install) |
| Config file | `crates/vibe-hud/ui/vitest.config.ts` — Wave 0 creates this |
| Quick run command | `cd crates/vibe-hud/ui && npm run test` (Vitest unit) |
| Full suite command | `cargo nextest run -p vibe-hud && cd crates/vibe-hud/ui && npm run test` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| HUD-01 | Tray icon created; click shows/hides window | manual-only (requires display) | — | N/A |
| HUD-02 | Sidebar snaps to screen edge | manual-only (requires display) | — | N/A |
| HUD-03 | Overlay click-through toggles on alert | manual-only (requires display) | — | N/A |
| HUD-04 | Dashboard panels render with snapshot data | unit (Vitest component) | `npm run test -- Dashboard` | ❌ Wave 0 |
| HUD-05 | Cost panel hidden when api_mode=false | unit (Vitest component) | `npm run test -- CostPanel` | ❌ Wave 0 |
| HUD-06 | Display mode switch applies correct window config | integration (Rust command) | `cargo nextest run -p vibe-hud test_set_display_mode` | ❌ Wave 0 |
| METR-05 | cost_usd correct for haiku/sonnet/opus token counts | unit (Rust) | `cargo nextest run -p vibe-core test_cost_usd` | ❌ Wave 0 |
| VIZ-01 | Graph nodes built from .planning/phases/ dir scan | unit (Rust command) | `cargo nextest run -p vibe-hud test_build_graph` | ❌ Wave 0 |
| VIZ-02 | Node click returns file content | unit (Rust command) | `cargo nextest run -p vibe-hud test_read_artifact` | ❌ Wave 0 |
| VIZ-03 | Active phase node highlighted by current_phase_id | unit (Vitest component) | `npm run test -- MemoryGraph` | ❌ Wave 0 |
| ALRT-01 | Alert class applied at 80%/90% thresholds | unit (Vitest) | `npm run test -- alerts` | ❌ Wave 0 |
| ALRT-02 | Weekly bar alert same threshold logic | unit (Vitest) | `npm run test -- alerts` | ❌ Wave 0 |
| ALRT-03 | Context window 50% shows info badge only | unit (Vitest) | `npm run test -- ContextBar` | ❌ Wave 0 |
| ALRT-04 | playChime called at correct thresholds | unit (Vitest, mock AudioContext) | `npm run test -- audio` | ❌ Wave 0 |
| ALRT-05 | Mute state suppresses playChime | unit (Vitest) | `npm run test -- audio` | ❌ Wave 0 |
| ALRT-06 | Cost alert threshold persisted to store | unit (Vitest, mock store) | `npm run test -- CostPanel` | ❌ Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo nextest run -p vibe-core -p vibe-hud` (Rust unit tests, < 10s)
- **Per wave merge:** `cargo nextest run -p vibe-core -p vibe-hud && cd crates/vibe-hud/ui && npm run test`
- **Phase gate:** Full suite green + manual smoke test of all three display modes on macOS (production DMG) before `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `crates/vibe-hud/ui/vitest.config.ts` — Vitest config for Svelte component tests
- [ ] `crates/vibe-hud/ui/src/tests/Dashboard.test.ts` — covers HUD-04
- [ ] `crates/vibe-hud/ui/src/tests/CostPanel.test.ts` — covers HUD-05, ALRT-06
- [ ] `crates/vibe-hud/ui/src/tests/alerts.test.ts` — covers ALRT-01..05
- [ ] `crates/vibe-hud/ui/src/tests/audio.test.ts` — covers ALRT-04, ALRT-05
- [ ] `crates/vibe-hud/ui/src/tests/MemoryGraph.test.ts` — covers VIZ-01, VIZ-03
- [ ] `crates/vibe-hud/ui/src/tests/ContextBar.test.ts` — covers ALRT-03
- [ ] `crates/vibe-core/src/pricing.rs` — covers METR-05 (function + tests)
- [ ] Framework install: `cd crates/vibe-hud/ui && npm install vitest @testing-library/svelte jsdom`

---

## Sources

### Primary (HIGH confidence)
- [Tauri v2 System Tray docs](https://v2.tauri.app/learn/system-tray/) — TrayIconBuilder API, event handling patterns
- [Tauri v2 Window Customization](https://v2.tauri.app/learn/window-customization/) — transparent, decorations, frameless window options
- [Tauri v2 Config Reference](https://v2.tauri.app/reference/config/) — tauri.conf.json window + tray options including macOSPrivateApi
- [tauri::tray docs.rs (2.10.2)](https://docs.rs/tauri/2.10.2/tauri/tray/struct.TrayIcon.html) — TrayIcon methods: set_title (macOS), set_tooltip (not Linux), set_visible
- [Tauri v2 Calling Frontend](https://v2.tauri.app/develop/calling-frontend/) — Channel API for ordered streaming
- [tauri-plugin-positioner docs](https://v2.tauri.app/plugin/positioner/) — Position enum, move_window usage
- [window-vibrancy README](https://github.com/tauri-apps/window-vibrancy/blob/dev/README.md) — apply_vibrancy, NSVisualEffectMaterial, macOS 10.10+ support, 0.6+ for Tauri v2
- [Svelte Flow 1.5.x](https://svelteflow.dev/) — subflows, custom nodes, MIT license, @xyflow/svelte
- [Tauri Store plugin](https://v2.tauri.app/plugin/store/) — LazyStore, persist settings
- [Tauri Window State plugin](https://v2.tauri.app/plugin/window-state/) — save/restore position and size

### Secondary (MEDIUM confidence)
- [Tauri issue #13415](https://github.com/tauri-apps/tauri/issues/13415) — transparent DMG bug confirmed open, no fix as of April 2026; frameless + vibrancy as recommended fallback (inferred from issue discussion)
- [tauri::async_runtime](https://docs.rs/tauri/latest/tauri/async_runtime/index.html) — use spawn over tokio::spawn in Tauri context
- [sparkline-svelte](https://github.com/bn-l/sparkline-svelte) — Svelte 5 sparkline component
- [Anthropic API Pricing](https://platform.claude.com/docs/en/about-claude/pricing) — token pricing for haiku/sonnet/opus (METR-05)
- [Web Audio API spec](https://webaudio.github.io/web-audio-api/) — AudioContext, BufferSource for chime playback

### Tertiary (LOW confidence)
- Tauri WebView audio autoplay behavior — needs validation spike in Wave 0; known issue that AudioContext requires prior user gesture (consistent with browser behavior, but Tauri-specific behavior unverified)
- `set_ignore_cursor_events` reliability on Linux — reported issues in GitHub tracker; needs manual test

---

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — all libraries verified via official Tauri v2 docs and crates.io
- Architecture: HIGH — Channel API, tray patterns, window mode patterns all from official docs
- Overlay mode: MEDIUM — bug is confirmed but workaround (vibrancy) is inferred, not officially documented as the canonical fallback
- Audio alerts: MEDIUM — Web Audio API approach is standard; Tauri bundled asset path for audio files needs Wave 0 validation spike
- Graph panel: HIGH — @xyflow/svelte subflows API verified; artifact discovery via fs plugin is straightforward

**Research date:** 2026-04-22
**Valid until:** 2026-05-22 (30 days — Tauri 2.x releases frequently; check tauri#13415 status before Phase 3 starts)
