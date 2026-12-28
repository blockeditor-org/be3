use super::*;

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
    let data = kept_account(&harness);
    let path = data.to_str().expect("a path in text");
    let accounts = || AccountStore::open(data.join("accounts.sqlite3")).expect("the accounts open");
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
