use super::*;

/// The person agreed to remove what does not read. By the time that is heard the session fails for
/// another reason: the stack goes on as it was, and nothing it keeps is removed.
#[test]
fn nothing_is_started_over_for_a_failure_that_passes() {
    let harness = be_host_testing::Harness::start();
    let (data, _relay) = kept_account_without_roots(&harness);
    let mut core = started(&data, String::new());
    opens(&mut core, |view| {
        matches!(view.opening, Some(Opening::Failed(_)))
    });
    let organization = Keeps::Organization(KeptOrganization {
        account: harness.account().into_bytes(),
        organization: harness.organization().into_bytes(),
    });
    for keeps in [Keeps::Accounts, Keeps::Organizations, organization] {
        core.ask(CoreCommand::StartOver(keeps));
        // Started over, it would stay stopped until the root's next instance.
        assert_eq!(be_host_stack::account(), Some(harness.account()));
    }
    let _ = std::fs::remove_dir_all(&data);
}
