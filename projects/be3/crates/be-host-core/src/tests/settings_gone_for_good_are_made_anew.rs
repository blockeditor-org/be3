use super::*;

/// The settings of a local account that are nowhere to be found any more, in part, will never open:
/// the account is given new ones, and opens.
#[test]
fn settings_gone_for_good_are_made_anew() {
    let harness = be_host_testing::Harness::start();
    let (account, data) = local();
    let mut core = started(&data, String::new());
    let gone = settings_of(&mut core);
    let content = be_block::SettingsContent::default();
    stopped_over(core, &harness, &account, gone, &content);
    let objects = std::path::Path::new(be_host_stack::instance::DATA).join("be-objects");
    std::fs::remove_dir_all(objects).expect("what blocks hold is kept there");

    let mut core = started(&data, String::new());
    assert_ne!(settings_of(&mut core), gone);
    let _ = std::fs::remove_dir_all(&data);
}
