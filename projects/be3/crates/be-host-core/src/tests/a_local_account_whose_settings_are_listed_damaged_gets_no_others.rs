use super::*;

/// What a local account's device keeps of its settings block does not read: nothing says that they
/// were never made, so the session says why it does not open, and makes no others.
#[test]
fn a_local_account_whose_settings_are_listed_damaged_gets_no_others() {
    let _harness = be_host_testing::Harness::start();
    let (_, data) = local();
    let mut core = started(&data, String::new());
    let settings = settings_of(&mut core);
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);

    let kept = std::path::Path::new(be_host_stack::instance::DATA);
    be_host_stack::testing::damage_summary(kept, settings);

    for _ in 0..2 {
        let mut core = started(&data, String::new());
        let view = opens(&mut core, |view| {
            matches!(view.opening, Some(Opening::Failed(_)))
        });
        let Some(Opening::Failed(failure)) = view.opening else {
            unreachable!()
        };
        assert!(failure.detail.contains("is damaged"), "{}", failure.detail);
        let roots = be_host_stack::query(be_host_stack::Query::Roots);
        let mut made = roots.iter().map(|node| node.content_type);
        assert!(!made.any(|made| made
            == <be_block::SettingsContent as be_block_content::BlockContent>::CONTENT_TYPE));
        core.stop();
        be_host_stack::stop_and_wait();
    }
    let _ = std::fs::remove_dir_all(&data);
}
