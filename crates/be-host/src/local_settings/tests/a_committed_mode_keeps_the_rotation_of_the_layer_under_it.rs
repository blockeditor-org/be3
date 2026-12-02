use be_block::display_settings::Rotation;

use super::*;

#[test]
fn a_committed_mode_keeps_the_rotation_of_the_layer_under_it() {
    let store = Store::open();
    let mut lower = Document::new(&DisplaySettings::default());
    lower.apply(&DisplaySettings::default().set_rotation(MONITOR, Some(Rotation::Clockwise90)));
    let mut sync = SettingsSync::<DisplaySettings> {
        contents: Some(LayerContents {
            every_device: Some(lower.root()),
            this_device: Some(DisplaySettings::default()),
        }),
        ..SettingsSync::default()
    };
    sync.receive(&store.store, lower.root());

    let here = SettingsLayer::ThisDevice;
    let write = slow_mode(&DisplaySettings::default());
    sync.commit(&store.store, vec![(here, write)]);

    let applied = sync.applied().expect("settings apply").clone();
    assert_eq!(applied.mode(MONITOR), Some(SLOW));
    assert_eq!(
        applied.rotation(MONITOR),
        Rotation::Clockwise90,
        "the edit to this device's layer leaves the rotation it inherits"
    );
    assert_eq!(store.saved(), Some(applied));
    assert_eq!(sync.layers().own(here).screen(MONITOR).rotation, None);
}
