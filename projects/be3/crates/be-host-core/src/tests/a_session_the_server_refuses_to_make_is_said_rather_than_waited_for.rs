use super::*;

/// The profile this device makes for itself is named after it, by a name the server refuses here:
/// the session never comes, and says why rather than that it loads.
#[test]
fn a_session_the_server_refuses_to_make_is_said_rather_than_waited_for() {
    let harness = be_host_testing::Harness::start();
    let data = kept_account(&harness);
    let mut core = started(&data, "n".repeat(70 * 1024));
    let view = opens(&mut core, |view| {
        matches!(view.opening, Some(Opening::Failed(_)))
    });
    let Some(Opening::Failed(failure)) = view.opening else {
        unreachable!()
    };
    assert_eq!(failure.why, NotOpened::Other);
    assert!(failure.detail.contains("refused"), "{}", failure.detail);
    let _ = std::fs::remove_dir_all(&data);
}
