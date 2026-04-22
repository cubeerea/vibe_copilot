//! vibe-mcp: Stateless MCP stdio server that proxies tool calls to the vibe-copilot daemon.
//! Usage: vibe-mcp --session-id <uuid>
//!
//! CC registers this binary in ~/.claude.json (user scope):
//!   claude mcp add -s user vibe-phase -- /path/to/vibe-mcp --session-id <uuid>

use clap::Parser;

mod server;
mod uds_client;

#[derive(Parser, Debug)]
#[command(name = "vibe-mcp", about = "vibe-copilot MCP stdio server")]
struct Cli {
    /// Session UUID that identifies this CC session to the daemon.
    /// Must match the session registered with the daemon via hooks.
    #[arg(long)]
    session_id: uuid::Uuid,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing to stderr (stdout is reserved for MCP stdio transport)
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_env("VIBE_LOG")
                .add_directive(tracing::Level::WARN.into()),
        )
        .init();

    let cli = Cli::parse();

    let uds = uds_client::UdsClient::connect_and_register(cli.session_id).await?;
    server::run(uds).await
}
