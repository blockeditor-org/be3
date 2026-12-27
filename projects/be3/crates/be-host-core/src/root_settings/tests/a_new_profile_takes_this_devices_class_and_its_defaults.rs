use super::*;

fn arrived(block: Uuid) {
    be_host_stack::wait_until("held the block", |shared| {
        shared.blocks.contains_key(&block).then_some(())
    });
}

fn new_profile(class: DeviceClass) -> (RootSettings, Uuid) {
    let mut settings = RootSettings::new(WORKSPACE_EDITOR);
    let block = settings.ensure().expect("the settings are made");
    be_host_stack::hold(block, SettingsContent::CONTENT_TYPE);
    arrived(block);
    let profile = settings
        .ensure_profile(Uuid::new_v4(), class.clone(), class.name())
        .expect("a profile is made");
    be_host_stack::hold(profile, SettingsProfileContent::CONTENT_TYPE);
    arrived(profile);
    (settings, profile)
}

#[test]
fn a_new_profile_takes_this_devices_class_and_its_defaults() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    be_host_stack::wait_until("listed the roots", |shared| {
        shared
            .graph
            .ready(be_host_stack::Query::Roots)
            .then_some(())
    });

    let (mut settings, profile) = new_profile(DeviceClass::EpaperTablet);
    let held = decode::<SettingsProfileContent>(profile)
        .expect("the profile has content")
        .root();
    assert_eq!(held.class, Some(DeviceClass::EpaperTablet));
    assert_eq!(
        RootSettings::named(profile, "Profile"),
        DeviceClass::EpaperTablet.name()
    );
    let display = held
        .kind(DisplaySettingsContent::CONTENT_TYPE)
        .expect("the profile keeps display settings of its own");
    be_host_stack::hold(display, DisplaySettingsContent::CONTENT_TYPE);
    arrived(display);
    let kept = decode::<DisplaySettingsContent>(display)
        .expect("the display settings have content")
        .root();
    assert_eq!(kept, DeviceClass::EpaperTablet.display_settings());
    assert_eq!(
        settings.take_set_up(),
        Some(profile),
        "the host opens it to set up"
    );
    assert_eq!(settings.take_set_up(), None, "once");

    let (mut settings, profile) = new_profile(DeviceClass::Desktop);
    let held = decode::<SettingsProfileContent>(profile)
        .expect("the profile has content")
        .root();
    assert_eq!(held.class, Some(DeviceClass::Desktop));
    assert!(held.kinds.is_empty(), "a desktop keeps nothing of its own");
    assert_eq!(settings.take_set_up(), None, "nothing to set up");
}
