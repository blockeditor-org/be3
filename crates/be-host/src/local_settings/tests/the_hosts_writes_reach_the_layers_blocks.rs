use be_block::display_settings::Rotation;

use super::*;

/// What the host writes reaches the layer's block, as the edits it sends make it of what the
/// block holds: a write made once the layers are read, and one made before, sent once they are.
/// A change another device makes to the block meanwhile stays, and what the block holds is not
/// sent again.
#[test]
fn the_hosts_writes_reach_the_layers_blocks() {
    let store = Store::open();
    let (every, this) = (Uuid::new_v4(), Uuid::new_v4());
    let mut turned = Document::new(&DisplaySettings::default());
    turned.apply(&DisplaySettings::default().set_rotation(MONITOR, Some(Rotation::Clockwise90)));
    let blocks = Blocks::with([(every, turned.root()), (this, DisplaySettings::default())]);
    let layers = Layers {
        every_device: Some(every),
        this_device: Some(this),
    };

    let mut sync = SettingsSync::<DisplaySettings> {
        held: HeldSettings::over(blocks.clone()),
        ..SettingsSync::default()
    };
    sync.set_layers(layers);
    sync.sync(&store.store);
    let write = sync.landing().write(SettingsLayer::ThisDevice, |own| {
        own.set_mode(MONITOR, Some(SLOW))
    });
    sync.commit(&store.store, vec![write]);
    assert_eq!(
        blocks.held(this).mode(MONITOR),
        Some(SLOW),
        "a write made once the layers are read reaches this device's block"
    );
    assert_eq!(
        blocks.held(this).screen(MONITOR).rotation,
        None,
        "it leaves the rotation this device inherits in the layer under it"
    );
    assert_eq!(
        blocks.held(every),
        turned.root(),
        "the layer under it is left alone"
    );

    // Another device turns the screen in this device's block.
    let turn = blocks
        .held(this)
        .set_rotation(MONITOR, Some(Rotation::Clockwise180));
    blocks.edit(this, &turn);
    let revision = blocks.revision(this);
    sync.heard(&be_host_stack::Changes {
        blocks: [this].into_iter().collect(),
        ..be_host_stack::Changes::default()
    });
    sync.sync(&store.store);
    assert_eq!(
        blocks.revision(this),
        revision,
        "what the block holds is not sent again"
    );
    let read = sync.layers().own(SettingsLayer::ThisDevice);
    assert_eq!(read.mode(MONITOR), Some(SLOW));
    assert_eq!(read.rotation(MONITOR), Rotation::Clockwise180);

    // A host whose layers are named but not read yet writes over what it applies, and sends
    // it once they are, over what the block holds: here it puts back the mode the block holds.
    let mut fast = Document::new(&turned.root());
    fast.apply(&turned.root().set_mode(MONITOR, Some(FAST)));
    let blocks = Blocks::with([(this, fast.root())]);
    let mut sync = SettingsSync::<DisplaySettings> {
        held: HeldSettings::over(blocks.clone()),
        applied: Some(fast.root()),
    };
    sync.set_layers(Layers {
        every_device: None,
        this_device: Some(this),
    });
    let write = sync
        .landing()
        .write(SettingsLayer::ThisDevice, |own| own.set_mode(MONITOR, None));
    sync.commit(&store.store, vec![write]);
    sync.sync(&store.store);
    let held = blocks.held(this);
    assert_eq!(
        held.mode(MONITOR),
        None,
        "a write made before the layers were read reaches the block once they are"
    );
    assert_eq!(
        held.rotation(MONITOR),
        Rotation::Clockwise90,
        "over what the block held"
    );
    assert_eq!(sync.layers().own(SettingsLayer::ThisDevice), held);

    // With no block for this device's layer (no device profile), a this-device write made
    // before the layers are read lands on every device's, as it would once they are.
    let blocks = Blocks::with([(every, turned.root())]);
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
    sync.sync(&store.store);
    let held = blocks.held(every);
    assert_eq!(
        held.mode(MONITOR),
        Some(SLOW),
        "the write reaches every device's block"
    );
    assert_eq!(held.rotation(MONITOR), Rotation::Clockwise90);
    assert_eq!(
        sync.applied().map(|applied| applied.mode(MONITOR)),
        Some(Some(SLOW)),
        "and reading the layers keeps it applied"
    );
}
