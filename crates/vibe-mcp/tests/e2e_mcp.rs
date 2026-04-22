//! E2E tests for vibe-mcp binary — spawns daemon + vibe-mcp, exercises all 4 MCP tools.
//! All tests marked #[ignore] until Wave 2 (02-03-PLAN.md) implements the server.

#[tokio::test]
#[ignore = "wave 2: vibe-mcp not yet implemented"]
async fn phase_start_returns_ack() {
    todo!("implement in 02-03-PLAN.md")
}

#[tokio::test]
#[ignore = "wave 2: vibe-mcp not yet implemented"]
async fn phase_complete_captures_payload() {
    todo!("implement in 02-03-PLAN.md")
}

#[tokio::test]
#[ignore = "wave 2: vibe-mcp not yet implemented"]
async fn request_compact_returns_id() {
    todo!("implement in 02-03-PLAN.md")
}

#[tokio::test]
#[ignore = "wave 2: vibe-mcp not yet implemented"]
async fn session_state_returns_snapshot() {
    todo!("implement in 02-03-PLAN.md")
}
