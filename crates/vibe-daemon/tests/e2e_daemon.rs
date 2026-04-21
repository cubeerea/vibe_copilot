//! End-to-end daemon tests: start daemon → send hooks → verify session state.
//! All tests are #[ignore] until Wave 4 implements the real assertions.
//! Wave 4 replaces the todo!() bodies and removes #[ignore].

#[tokio::test]
#[ignore = "Wave 4: implement after dump CLI is wired"]
async fn e2e_daemon_starts_and_accepts_session_start() {
    todo!("spawn daemon in tempdir, send SessionStart hook, assert session appears in dump output")
}

#[tokio::test]
#[ignore = "Wave 4: implement after dump CLI is wired"]
async fn e2e_five_hooks_produce_expected_snapshot() {
    todo!("SessionStart + UserPromptSubmit + PreToolUse + PostToolUse + verify dump shows active_tool_calls=0")
}

#[tokio::test]
#[ignore = "Wave 4: implement after dump CLI is wired"]
async fn e2e_stale_socket_unlinked_on_restart() {
    todo!("write a dummy file at daemon.sock path, start daemon, verify it starts cleanly")
}
