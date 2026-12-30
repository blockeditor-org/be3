use super::*;

/// The account's settings name a profile for this device that is no block: the device is given a new
/// one, and the person is told that what the earlier one held is lost.
#[test]
fn a_profile_the_settings_name_that_is_nowhere_is_made_anew_and_said() {
    let harness = be_host_testing::Harness::start();
    let (account, data) = local();
    let mut core = started(&data, String::new());
    let settings = settings_of(&mut core);
    let client = core.device().expect("it is known").client;
    let mut content = be_block::SettingsContent::default();
    content.apply(&be_block::Settings::add_profile(client, Uuid::new_v4()));
    stopped_over(core, &harness, &data, &account, settings, &content);
    let lost = || {
        let told = be_host_base::notices::shown();
        told.into_iter()
            .any(|notice| notice.message == be_block::root_settings::SETTINGS_LOST)
    };
    be_host_base::notices::clear();

    let mut core = started(&data, String::new());
    assert_eq!(settings_of(&mut core), settings);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !lost() {
        assert!(std::time::Instant::now() < deadline, "it is never said");
        core.step(&mut |_, _| false);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = std::fs::remove_dir_all(&data);
}
