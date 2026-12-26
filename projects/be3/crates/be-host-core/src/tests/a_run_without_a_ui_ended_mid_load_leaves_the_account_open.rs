use be_host_stack::accounts::{AccountStore, SavedAccount, ServerLocation};
use be_host_stack::instance::CoreStart;

use crate::instance::InstanceCore;

/// A push's root ends once it answered, or for the activity, and may be ended at any moment: with
/// the blocks still opening, the next run still opens the account. It leaves the mark of a run
/// with a UI that ended mid-work as it is.
#[test]
fn a_run_without_a_ui_ended_mid_load_leaves_the_account_open() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    // The stack opens no block meanwhile, as with a slow disk.
    let disk_held = |held| {
        be_host_stack::lifecycle(be_wasm_host_types::Lifecycle::SavesHeld(held));
    };
    disk_held(true);
    let data = std::env::temp_dir().join(format!("be3-test-core-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&data).expect("a directory");
    let path = data.to_str().expect("a path in text");
    let account = SavedAccount {
        server: ServerLocation::Remote(harness.url().to_owned()),
        id: harness.account(),
        email: String::new(),
        name: "Counter".to_owned(),
        token: harness.token().to_owned(),
        last_organization_id: Some(harness.organization()),
        authorization: None,
    };
    let accounts = || AccountStore::open(data.join("accounts.sqlite3")).expect("the accounts open");
    let kept = accounts();
    kept.save_account(&account).expect("the account is kept");
    kept.set_identity(&account, harness.identity())
        .expect("its keys are kept");
    let organization = be_block_protocol::Organization {
        id: harness.organization(),
        name: "Counters".to_owned(),
        kind: be_block_protocol::OrganizationKind::Personal,
        role: be_block_protocol::OrganizationRole::Administrator,
        escrows: Vec::new(),
    };
    kept.set_last_organization(&account, account.last_organization_id)
        .expect("its organization is kept");
    kept.set_last_organization_details(&account, &organization)
        .expect("its organization is kept");
    kept.set_active_account(&account)
        .expect("it is the active account");
    kept.mark_clean().expect("the clean end is kept");
    drop(kept);
    let ends = || accounts().unclean_ends().expect("the mark is read");
    let run = |background| {
        let mut core = InstanceCore::open(path, background).expect("the core opens");
        core.start(CoreStart {
            dev_workspace: None,
            device: Default::default(),
            device_name: String::new(),
            desktop: false,
        });
        assert_eq!(
            be_host_stack::running_organization(),
            Some(harness.organization())
        );
        be_host_stack::open(uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
        core.step(&mut |_, _| false);
        assert!(!crate::stack_settled(), "the blocks still load");
        core.step(&mut |_, _| false);
    };

    run(true);
    assert_eq!(ends(), 0);
    run(false);
    assert_eq!(ends(), 1);
    run(true);
    assert_eq!(ends(), 1);
    disk_held(false);
    let _ = std::fs::remove_dir_all(&data);
}
