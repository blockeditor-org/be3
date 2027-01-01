use super::*;

/// A guest of the organization open makes its settings at the root as a guest's, owner-only,
/// when it chooses a session (`ensure_settings`), opens one (`ensure_session`), or makes a
/// session or a profile: each tells the stack first that the account is a guest. The stack's
/// graph does not say whether a block is owner-only, so what is asserted is what decides it.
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
    let store = AccountStore::open(directory.join(be_host_stack::accounts::ACCOUNTS_FILE))
        .expect("the accounts open");
    let mut state = StackState::open(store, false).expect("the stack's state opens");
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
    state.ensure_session(be_block::DeviceClass::Desktop, "Desktop");
    assert!(
        be_host_stack::guest(),
        "opening a session says so too, before it makes anything"
    );
    // So do making a session and a profile, each of which may come in the same drain of
    // commands as opening another organization.
    be_host_stack::set_guest(false);
    state.open_new_session(be_sdk_manifest::WORKSPACE_EDITOR);
    assert!(be_host_stack::guest(), "making a session says so too");
    be_host_stack::set_guest(false);
    state.new_profile();
    assert!(be_host_stack::guest(), "making a profile says so too");

    // Of the files' sections a guest has the page of what is shared with it alone.
    let (account, organization) = be_host_stack::identity().expect("the account is open");
    let page = |section: be_block::FilesSection| section.block(organization, account);
    let made = |block| be_host_stack::node(block).is_some();
    let mut ensure = || {
        state.ensure_session(be_block::DeviceClass::Desktop, "Desktop");
    };
    until_by(|| made(page(be_block::FilesSection::Shared)), &mut ensure);
    ensure();
    assert!(!made(page(be_block::FilesSection::Deleted)));
    let _ = std::fs::remove_dir_all(&directory);
}
