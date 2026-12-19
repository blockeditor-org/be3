use be_block::display_settings::Rotation;

use super::*;

#[test]
fn a_committed_mode_keeps_the_rotation_of_the_layer_under_it() {
    let mut lower = Document::new(&DisplaySettings::default());
    lower.apply(&DisplaySettings::default().set_rotation(MONITOR, Some(Rotation::Clockwise90)));
    let mut held = HeldSettings::<DisplaySettings> {
        contents: Some(LayerContents {
            every_device: Some(lower.root()),
            this_device: Some(DisplaySettings::default()),
        }),
        ..HeldSettings::default()
    };

    let here = SettingsLayer::ThisDevice;
    let write = slow_mode(&DisplaySettings::default());
    let settings = held.commit(vec![(here, write)], Some(lower.root()));

    assert_eq!(settings.mode(MONITOR), Some(SLOW));
    assert_eq!(
        settings.rotation(MONITOR),
        Rotation::Clockwise90,
        "the edit to this device's layer leaves the rotation it inherits"
    );
    assert_eq!(held.layers().own(here).screen(MONITOR).rotation, None);
}
