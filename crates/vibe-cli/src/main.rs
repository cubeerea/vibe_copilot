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
            use futures::SinkExt;
            use interprocess::local_socket::traits::tokio::Stream as _;
            use tokio::io::AsyncReadExt;
            use tokio_util::codec::{Framed, LengthDelimitedCodec};

            // Read CC's statusline JSON from stdin (best-effort 200ms budget)
            let mut input = String::new();
            let _ = tokio::time::timeout(
                std::time::Duration::from_millis(200),
                tokio::io::stdin().read_to_string(&mut input),
            )
            .await;

            if !input.trim().is_empty() {
                // Parse statusline JSON → StatuslinePayload → StatusBridge request
                if let Ok(payload) = vibe_daemon::metrics::status_poll::parse_statusline(&input) {
                    let update = payload.to_status_update();
                    // Only send if we have a session_id (may be absent in some CC contexts)
                    if let Some(session_id) = payload.session_id {
                        let req = vibe_ipc::DaemonRequest::StatusBridge {
                            session_id,
                            session_usage_pct: update.session_usage_pct,
                            weekly_rate_limit_pct: update.weekly_rate_limit_pct,
                            context_window_used_pct: update.context_window_used_pct,
                        };
                        // Connect to daemon and send (best-effort — never block CC)
                        let _ =
                            tokio::time::timeout(std::time::Duration::from_millis(150), async {
                                let socket_name = vibe_daemon::hooks::server::daemon_socket_path()?;
                                let stream =
                                    interprocess::local_socket::tokio::Stream::connect(socket_name)
                                        .await?;
                                let mut framed = Framed::new(stream, LengthDelimitedCodec::new());
                                let bytes = serde_json::to_vec(&req)?;
                                framed.send(bytes::Bytes::from(bytes)).await?;
                                Ok::<_, anyhow::Error>(())
                            })
                            .await;
                    }
                }
            }

            // CC expects a status string on stdout
            println!("vibe-copilot: active");
            Ok(())
        }
    }
}
