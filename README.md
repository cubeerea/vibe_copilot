# Vibe Copilot

Vibe Copilot is an advanced AI assistant and system integration toolkit. This repository contains the core systems that enable seamless AI interaction, tracking, and debugging using modern web, Rust, and Tauri technologies.

## Architecture & Crates

The project is structured as a Cargo workspace with several interconnected crates:

- **vibe-cli**: Command-line interface for managing and interacting with the Vibe Copilot ecosystem.
- **vibe-core**: The core logic, traits, operations, and shared primitives used across the workspace.
- **vibe-daemon**: Background service managing sessions, logging, context aggregation, and model communication.
- **vibe-hook**: System hooks for observing system state and user interactions.
- **vibe-ipc**: Inter-Process Communication abstractions (sockets/pipes) enabling the daemon, HUD, and CLI to communicate seamlessly.
- **vibe-mcp**: Implementation of the Model Context Protocol (MCP) to standardize communication between the copilot and various underlying AI models.
- **vibe-hud**: A lightweight, transparent, overlay interface built with [Tauri](https://tauri.app/) and [Svelte 5](https://svelte.dev/). Provides a quick visual dashboard, memory graphs, and interaction panels.

## Getting Started

### Prerequisites

- [Rust & Cargo](https://rustup.rs/) (latest stable)
- [Node.js](https://nodejs.org/) & `npm` (v18+)

### Building and Running the HUD

The HUD is built using Tauri (Rust backend) and Vite/Svelte (frontend). 

1. **Install Frontend Dependencies:**
   ```bash
   cd crates/vibe-hud
   npm install
   ```

2. **Run in Development Mode:**
   To spin up the Vite dev server and launch the Tauri window with hot-reloading:
   ```bash
   cd crates/vibe-hud
   npm run tauri:dev
   ```

3. **Build for Production:**
   ```bash
   cd crates/vibe-hud
   npm run tauri:build
   ```

### Running the Daemon

The daemon coordinates the background intelligence and MCP streams.

```bash
cargo run -p vibe-daemon
```

## Contributing

1. Ensure codebase matches `rustfmt` standard.
2. Verify all UI components pass the Svelte testing lib checks.
3. Test IPC connectivity if making changes to `vibe-ipc` or `vibe-daemon`.

## License

Proprietary / All Rights Reserved.
