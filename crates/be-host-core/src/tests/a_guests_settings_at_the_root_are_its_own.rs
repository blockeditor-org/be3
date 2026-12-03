use super::*;

/// A guest of the organization open makes its settings at the root as a guest's, owner-only,
/// when it chooses a session (`ensure_settings`) as when it opens one (`ensure_session`): both
/// tell the stack first that the account is a guest.
#[test]
fn a_guests_settings_at_the_root_are_its_own() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    be_host_stack::wait_until("listed the roots", |shared| {
        shared
            .graph
            .ready(be_host_stack::Query::Roots)
            .then_some(())
    });
    let directory = std::env::temp_dir().join(format!("be-host-core-guest-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&directory).expect("the directory is made");
    let store = AccountStore::open(directory.join(be_host_base::host_state::ACCOUNTS_FILE))
        .expect("the accounts open");
    let mut state = StackState::open(store).expect("the stack's state opens");
    state.organization = Some(Organization {
        id: Uuid::new_v4(),
        name: "Looms".to_owned(),
        kind: be_block_protocol::OrganizationKind::Company,
        role: OrganizationRole::Guest,
        escrows: Vec::new(),
    });
    be_host_stack::set_guest(false);

    // Said before they are made, so the stack makes them owner-only (`RootSettings::create`).
    state.ensure_settings().expect("the settings are made");
    assert!(be_host_stack::guest(), "the account is said to be a guest");
    be_host_stack::set_guest(false);
    state.ensure_session(be_block::DeviceClass::Desktop);
    assert!(
        be_host_stack::guest(),
        "opening a session says so too, before it makes anything"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
