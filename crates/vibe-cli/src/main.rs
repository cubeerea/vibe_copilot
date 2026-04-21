//! vibe-copilot: User-facing CLI. Delegates to vibe-daemon library.
//! Phase 1 commands: daemon (start), dump (query).

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "vibe-copilot",
    version,
    about = "Vibe Copilot — CC companion HUD"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the background daemon
    Daemon,
    /// Print live metrics for a running CC session
    Dump {
        /// Session ID (UUID from CC logs)
        session_id: String,
    },
    /// Forward statusline JSON from CC to the running daemon (used in settings.json)
    StatusBridge,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(tracing_subscriber::EnvFilter::from_env("VIBE_LOG"))
        .init();

    let cli = Cli::parse();
    match cli.command {
        Commands::Daemon => {
            // Wave 2: vibe_daemon::run_daemon().await
            tracing::info!("daemon stub (Wave 2)");
            Ok(())
        }
        Commands::Dump { session_id } => {
            // Wave 4: vibe_daemon::run_dump(&session_id).await
            tracing::info!(%session_id, "dump stub (Wave 4)");
            Ok(())
        }
        Commands::StatusBridge => {
            // Wave 3: vibe_daemon::run_status_bridge().await
            tracing::info!("status-bridge stub (Wave 3)");
            Ok(())
        }
    }
}
