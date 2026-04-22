//! vibe-copilot daemon binary entry point.
//! Subcommands: daemon (start), dump (query live state).

use clap::{Parser, Subcommand};
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Parser)]
#[command(name = "vibe-daemon", version, about = "Vibe Copilot daemon")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the persistent daemon (binds UDS, tails JSONL, exposes metrics)
    Daemon,
    /// Print live metrics for a session (connects to running daemon)
    Dump {
        /// Session ID to query
        session_id: String,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Stderr-only tracing. stdout reserved for Phase 2 MCP JSON-RPC.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_env("VIBE_LOG")
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();

    let cli = Cli::parse();
    match cli.command {
        Commands::Daemon => {
            let registry_handle = vibe_daemon::registry::RegistryHandle::new();
            let registry = registry_handle.registry.clone();
            let registry_arc = Arc::new(Mutex::new(registry_handle));

            // Spawn JSONL tailer (background OS thread, 100ms debounce)
            vibe_daemon::jsonl::tailer::spawn_jsonl_tailer(registry.clone())?;

            tracing::info!("vibe-daemon running (UDS + JSONL tailer active)");

            // Run UDS ingress (blocks until error or shutdown)
            let mcp_map = vibe_daemon::hooks::server::McpConnectionMap::default();
            vibe_daemon::run_ingress(registry_arc, mcp_map).await?;
        }
        Commands::Dump { session_id } => {
            vibe_daemon::run_dump(&session_id).await?;
        }
    }
    Ok(())
}
