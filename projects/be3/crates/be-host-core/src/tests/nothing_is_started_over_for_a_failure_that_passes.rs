use super::*;

/// The person agreed to remove what does not read. By the time that is heard the session fails for
/// another reason: the stack goes on as it was, and nothing it keeps is removed.
#[test]
fn nothing_is_started_over_for_a_failure_that_passes() {
    let harness = be_host_testing::Harness::start();
    let data = kept_account(&harness);
    let mut core = started(&data, String::new());
    be_host_stack::wait_until("listed the roots", |shared| {
        (shared.graph.ready(be_host_stack::Query::Roots)).then_some(())
    });
    be_host_stack::fail_listings(be_host_stack::Query::Roots, "The server gave up.");
    opens(&mut core, |view| {
        matches!(view.opening, Some(Opening::Failed(_)))
    });
    let organization = Keeps::Organization(KeptOrganization {
        account: harness.account().into_bytes(),
        organization: harness.organization().into_bytes(),
    });
    for keeps in [Keeps::Accounts, Keeps::Organizations, organization] {
        core.ask(CoreCommand::StartOver(keeps));
        // One started again would have listed nothing yet.
        assert!(be_host_stack::failure(be_host_stack::Query::Roots).is_some());
    }
    let _ = std::fs::remove_dir_all(&data);
}
