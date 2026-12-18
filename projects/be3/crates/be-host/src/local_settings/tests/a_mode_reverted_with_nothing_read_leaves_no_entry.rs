use be_block_content::SettingsLayer;

use super::*;

/// A mode set and then reverted while no layer's content is read leaves the screen with no
/// mode, in what is applied and in what is written once the layer is read.
#[test]
fn a_mode_reverted_with_nothing_read_leaves_no_entry() {
    let store = Store::open();
    let mut sync = SettingsSync::<DisplaySettings>::default();
    for mode in [Some(SLOW), None] {
        let write = sync
            .landing()
            .write(SettingsLayer::ThisDevice, |own| own.set_mode(MONITOR, mode));
        sync.commit(&store.store, vec![write]);
    }
    let applied = sync.applied().expect("settings apply");
    assert_eq!(applied.mode(MONITOR), None);
    assert!(applied.screen_ids().is_empty(), "no screen is named");

    let written = sync
        .held()
        .pending_over(SettingsLayer::ThisDevice, &DisplaySettings::default());
    assert!(
        written.screen_ids().is_empty(),
        "the layer, once read, names no screen either"
    );
}
