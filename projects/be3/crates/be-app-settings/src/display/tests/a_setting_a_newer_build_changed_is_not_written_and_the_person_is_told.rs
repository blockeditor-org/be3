use super::*;

/// A document whose root holds nothing but field 100, which holds nothing and must be understood.
const NEWER: [u8; 5] = [0x18, 3, 0x00, 0x91, 0x03];

/// A setting of a layer a newer build wrote into stays as it was, and the person is told why
/// rather than see it spring back under a toast that says it changed.
#[test]
fn a_setting_a_newer_build_changed_is_not_written_and_the_person_is_told() {
    let mut settings = Harness::new().on_this_device();
    let block = settings.block;
    let newer = DisplaySettingsContent::decode(&NEWER).expect("a build reads what it knows");
    settings.editor.hold(Some(block), newer);
    settings.editor.run();

    settings.choose(THEME, 1);
    let held = settings
        .editor
        .content::<DisplaySettingsContent>(Some(block));
    assert_eq!(held.encode(), NEWER);
    let told = "A newer version of be-host changed the Display settings. Update this device to \
                make changes there.";
    assert_eq!(settings.editor.take_reported_failures(), [told]);
    assert!(!settings.says("Theme now applies on your devices"));
}
