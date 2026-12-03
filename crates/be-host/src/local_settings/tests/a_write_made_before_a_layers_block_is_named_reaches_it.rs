use super::*;

/// A this-device write made while only every device's layer has a block is kept for this
/// device's layer, and reaches its block once that is named and read.
#[test]
fn a_write_made_before_a_layers_block_is_named_reaches_it() {
    let store = Store::open();
    let (every, this) = (Uuid::new_v4(), Uuid::new_v4());
    let blocks = Blocks::with([
        (every, DisplaySettings::default()),
        (this, DisplaySettings::default()),
    ]);
    let mut sync = SettingsSync::<DisplaySettings> {
        held: HeldSettings::over(blocks.clone()),
        ..SettingsSync::default()
    };
    sync.set_layers(Layers {
        every_device: Some(every),
        this_device: None,
    });
    let write = sync.landing().write(SettingsLayer::ThisDevice, |own| {
        own.set_mode(MONITOR, Some(SLOW))
    });
    sync.commit(&store.store, vec![write]);

    sync.set_layers(Layers {
        every_device: Some(every),
        this_device: Some(this),
    });
    sync.sync(&store.store);
    assert_eq!(
        blocks.held(this).mode(MONITOR),
        Some(SLOW),
        "the write reaches this device's block once it is named"
    );
    assert_eq!(blocks.held(every).mode(MONITOR), None);
}
