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
            let registry = Arc::new(Mutex::new(vibe_daemon::registry::RegistryHandle::new()));
            tracing::info!("starting vibe-daemon");
            vibe_daemon::run_ingress(registry).await?;
        }
        Commands::Dump { session_id } => {
            tracing::info!(%session_id, "dump (Wave 4)");
        }
    }
    Ok(())
}
