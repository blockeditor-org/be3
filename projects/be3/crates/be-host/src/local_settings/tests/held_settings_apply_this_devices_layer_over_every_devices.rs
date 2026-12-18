use be_block::ThemeKind;

use super::*;

/// The settings the stack's instance holds (`apply_held`) are applied and saved with this
/// device's layer over every device's, a setting this device leaves unset following every
/// device's; held settings with a layer that does not decode leave what is applied and saved
/// as it was.
#[test]
fn held_settings_apply_this_devices_layer_over_every_devices() {
    let store = Store::open();
    let mut sync = SettingsSync::<DisplaySettings>::default();
    let theme = |theme: Option<ThemeKind>| {
        let mut document = Document::new(&DisplaySettings::default());
        document.apply(&DisplaySettings::set_theme(theme));
        document.encode()
    };

    sync.apply_held(
        &store.store,
        be_wasm_stack_api::LayerSettings {
            every_device: Some(theme(Some(ThemeKind::Light))),
            this_device: Some(theme(None)),
        },
    );
    let applied = |sync: &SettingsSync<DisplaySettings>| sync.applied().map(DisplaySettings::theme);
    assert_eq!(
        applied(&sync),
        Some(ThemeKind::Light),
        "an unset theme follows every device"
    );

    sync.apply_held(
        &store.store,
        be_wasm_stack_api::LayerSettings {
            every_device: Some(theme(Some(ThemeKind::Light))),
            this_device: Some(theme(Some(ThemeKind::Dark))),
        },
    );
    assert_eq!(
        applied(&sync),
        Some(ThemeKind::Dark),
        "this device's layer is over"
    );
    let saved = store.saved();
    assert_eq!(
        saved.as_ref().map(DisplaySettings::theme),
        Some(ThemeKind::Dark)
    );

    sync.apply_held(
        &store.store,
        be_wasm_stack_api::LayerSettings {
            every_device: Some(theme(Some(ThemeKind::Light))),
            this_device: Some(vec![1, 2, 3]),
        },
    );
    assert_eq!(
        applied(&sync),
        Some(ThemeKind::Dark),
        "nothing undecodable is applied"
    );
    assert_eq!(store.saved(), saved, "nor saved");
}
