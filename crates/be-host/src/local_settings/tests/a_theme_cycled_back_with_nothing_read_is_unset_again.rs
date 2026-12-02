use be_block_content::SettingsLayer;

use super::*;

/// Writes made while no layer's content is read land on the settings applied, each on what the
/// one before left: the theme cycled from the system's to light, dark and back is unset again,
/// and its writes, sent once the layer is read, leave it unset there too.
#[test]
fn a_theme_cycled_back_with_nothing_read_is_unset_again() {
    let store = Store::open();
    let mut sync = SettingsSync::<DisplaySettings>::default();
    let setting = DisplaySettings::theme_setting();
    for next in [
        Some(beui::ThemeKind::Light),
        Some(beui::ThemeKind::Dark),
        None,
    ] {
        let write = sync
            .landing()
            .write(SettingsLayer::EveryDevice, |own| setting.set(own, next));
        sync.commit(&store.store, vec![write]);
        assert_eq!(
            sync.applied().and_then(|settings| setting.get(settings)),
            next
        );
    }

    let written = sync
        .held()
        .pending_over(SettingsLayer::EveryDevice, &DisplaySettings::default());
    assert_eq!(
        setting.get(&written),
        None,
        "the layer, once read, is left unset too"
    );
}
