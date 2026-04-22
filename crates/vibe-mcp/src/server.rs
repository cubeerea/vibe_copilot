//! VibeMcpServer — MCP stdio server with 4 tools backed by daemon UDS calls.
//! Uses rmcp 1.5.0 macro triad: #[tool_router] + #[tool] + #[tool_handler].

use std::sync::Arc;

use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    tool, tool_handler, tool_router,
    transport::stdio,
    ErrorData, ServerHandler, ServiceExt,
};
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::uds_client::UdsClient;

#[derive(Clone)]
pub struct VibeMcpServer {
    uds: Arc<Mutex<UdsClient>>,
    // rmcp requires this field to be named `tool_router` (rmcp Pitfall 3).
    // It is read by the rmcp derive macro; the compiler cannot see that use.
    #[allow(dead_code)]
    tool_router: ToolRouter<VibeMcpServer>,
}

// ---- Parameter structs (JsonSchema required by rmcp schemars feature) ----

#[derive(Debug, Deserialize, JsonSchema)]
struct PhaseStartParams {
    /// Unique identifier for this phase (e.g. "auth-jwt", "refactor-session-store")
    phase_id: String,
    /// One sentence describing what this phase accomplishes
    description: String,
    /// Approximate number of discrete steps planned (1-20)
    expected_steps: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct PhaseCompleteParams {
    /// Same phase_id used in phase_start
    phase_id: String,
    /// What was accomplished (2-4 sentences)
    summary: String,
    /// What comes next (brief comma-separated list or sentences)
    next_steps: String,
}

// ---- Tool implementations ----

#[tool_router]
impl VibeMcpServer {
    pub fn new(uds: UdsClient) -> Self {
        Self {
            uds: Arc::new(Mutex::new(uds)),
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Signal the start of a phase boundary. Call at the beginning of a clearly scoped unit of work (new feature, refactor, task from a plan). Records the phase in the daemon so --dump shows it immediately."
    )]
    async fn phase_start(
        &self,
        Parameters(PhaseStartParams {
            phase_id,
            description,
            expected_steps,
        }): Parameters<PhaseStartParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let req = vibe_ipc::DaemonRequest::PhaseStart {
            phase_id,
            description,
            expected_steps,
        };
        let resp = self
            .uds
            .lock()
            .await
            .send_request(req)
            .await
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;

        match resp {
            vibe_ipc::DaemonResponse::Ack => Ok(CallToolResult::success(vec![Content::text(
                "phase started",
            )])),
            vibe_ipc::DaemonResponse::Error { message } => {
                Err(ErrorData::internal_error(message, None))
            }
            _ => Err(ErrorData::internal_error(
                "unexpected daemon response",
                None,
            )),
        }
    }

    #[tool(
        description = "Signal the completion of a phase. Call when planned work is verifiably done and tests pass. Captures the summary for the compact pipeline."
    )]
    async fn phase_complete(
        &self,
        Parameters(PhaseCompleteParams {
            phase_id,
            summary,
            next_steps,
        }): Parameters<PhaseCompleteParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let req = vibe_ipc::DaemonRequest::PhaseComplete {
            phase_id,
            summary,
            next_steps,
        };
        let resp = self
            .uds
            .lock()
            .await
            .send_request(req)
            .await
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;

        match resp {
            vibe_ipc::DaemonResponse::Ack => Ok(CallToolResult::success(vec![Content::text(
                "phase complete captured",
            )])),
            vibe_ipc::DaemonResponse::Error { message } => {
                Err(ErrorData::internal_error(message, None))
            }
            _ => Err(ErrorData::internal_error(
                "unexpected daemon response",
                None,
            )),
        }
    }

    #[tool(
        description = "Request compaction at the next clean boundary. Returns a request_id immediately without blocking. Does not trigger compaction — signals intent to the daemon."
    )]
    async fn request_compact(&self) -> Result<CallToolResult, ErrorData> {
        let resp = self
            .uds
            .lock()
            .await
            .send_request(vibe_ipc::DaemonRequest::RequestCompact)
            .await
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;

        match resp {
            vibe_ipc::DaemonResponse::CompactRequestId { request_id } => {
                Ok(CallToolResult::success(vec![Content::text(format!(
                    "compact requested: {}",
                    request_id
                ))]))
            }
            vibe_ipc::DaemonResponse::Error { message } => {
                Err(ErrorData::internal_error(message, None))
            }
            _ => Err(ErrorData::internal_error(
                "unexpected daemon response",
                None,
            )),
        }
    }

    #[tool(
        description = "Return current session snapshot including metrics, phase info, and counters. Returns immediately (non-streaming)."
    )]
    async fn session_state(&self) -> Result<CallToolResult, ErrorData> {
        let resp = self
            .uds
            .lock()
            .await
            .send_request(vibe_ipc::DaemonRequest::GetSnapshot)
            .await
            .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;

        match resp {
            vibe_ipc::DaemonResponse::Snapshot(snap) => {
                let json = serde_json::to_string_pretty(&snap)
                    .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
                Ok(CallToolResult::success(vec![Content::text(json)]))
            }
            vibe_ipc::DaemonResponse::Error { message } => {
                Err(ErrorData::internal_error(message, None))
            }
            _ => Err(ErrorData::internal_error(
                "unexpected daemon response",
                None,
            )),
        }
    }
}

#[tool_handler]
impl ServerHandler for VibeMcpServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(
            "Vibe Copilot MCP server. Use phase_start/phase_complete to signal boundaries.",
        )
    }
}

/// Start the MCP stdio server with the given UDS connection.
pub async fn run(uds: UdsClient) -> anyhow::Result<()> {
    let server = VibeMcpServer::new(uds);
    let service = server
        .serve(stdio())
        .await
        .map_err(|e| anyhow::anyhow!("MCP server error: {}", e))?;
    service
        .waiting()
        .await
        .map_err(|e| anyhow::anyhow!("MCP server closed: {}", e))?;
    Ok(())
}
