use super::*;

/// A server that is reached and does not list what lies at the root is not asked again: the
/// session has no settings to open by, and says why until the listing comes.
#[test]
fn a_root_listing_the_server_refuses_is_said_rather_than_waited_for() {
    let harness = be_host_testing::Harness::start();
    let data = kept_account(&harness);
    let mut core = started(&data, String::new());
    // Listed before the core heard it, so nothing was made there yet.
    be_host_stack::wait_until("listed the roots", |shared| {
        (shared.graph.ready(be_host_stack::Query::Roots)).then_some(())
    });
    be_host_stack::fail_listings(be_host_stack::Query::Roots, "The server gave up.");
    let view = opens(&mut core, |view| {
        matches!(view.opening, Some(Opening::Failed(_)))
    });
    let Some(Opening::Failed(failure)) = view.opening else {
        unreachable!()
    };
    assert_eq!(failure.why, NotOpened::Other);
    assert_eq!(failure.detail, "The server gave up.");

    be_host_stack::refetch(be_host_stack::Query::Roots);
    opens(&mut core, |view| view.settings.is_some());
    let _ = std::fs::remove_dir_all(&data);
}
