use super::*;

/// The account's settings name a session for this device that is no block: it is not waited for,
/// and the device is given a new one.
#[test]
fn a_session_the_settings_name_that_is_nowhere_is_made_anew() {
    let harness = be_host_testing::Harness::start();
    let (account, data) = local();
    let mut core = started(&data, String::new());
    let settings = settings_of(&mut core);
    let client = core.device().expect("it is known").client;
    let nowhere = Uuid::new_v4();
    let mut content = be_block::SettingsContent::default();
    content.apply(&be_block::Settings::add_session(
        be_sdk_manifest::WORKSPACE_EDITOR,
        client,
        nowhere,
    ));
    stopped_over(core, &harness, &data, &account, settings, &content);

    let mut core = started(&data, String::new());
    assert_eq!(settings_of(&mut core), settings);
    assert_ne!(core.showing(), Some(nowhere));
    let _ = std::fs::remove_dir_all(&data);
}
