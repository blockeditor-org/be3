use super::*;

/// A server that is reached and does not list what lies at the root is not asked again: the
/// session has no settings to open by, and says why until the listing comes.
#[test]
fn a_root_listing_the_server_refuses_is_said_rather_than_waited_for() {
    let harness = be_host_testing::Harness::start();
    let (data, _relay) = kept_account_without_roots(&harness);
    let mut core = started(&data, String::new());
    let view = opens(&mut core, |view| {
        matches!(view.opening, Some(Opening::Failed(_)))
    });
    let Some(Opening::Failed(failure)) = view.opening else {
        unreachable!()
    };
    assert_eq!(failure.why, NotOpened::Other);
    assert_eq!(failure.detail, "Couldn't load your blocks");

    harness.server().fail_reads(None);
    be_host_stack::refetch(be_host_stack::Query::Roots);
    opens(&mut core, |view| view.settings.is_some());
    let _ = std::fs::remove_dir_all(&data);
}
