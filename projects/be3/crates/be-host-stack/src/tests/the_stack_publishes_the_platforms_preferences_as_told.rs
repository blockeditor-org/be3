use be_lib_ui_types::effect::HostEffects;
use be_lib_ui_types::{PreferenceLayer, ThemeKind};
use be_wasm_host_types::Lifecycle;

/// What the platform prefers comes to the stack as the root is told it, and the stack publishes
/// it to the editors that watch it (`PreferenceSourcesWatch`): Settings shows the theme a device
/// that sets none has.
#[test]
fn the_stack_publishes_the_platforms_preferences_as_told() {
    let system = PreferenceLayer {
        theme: Some(ThemeKind::Light),
        ..Default::default()
    };
    crate::lifecycle(Lifecycle::Preferences {
        system,
        developer: Default::default(),
        effects: HostEffects::Drawn,
    });
    let published = be_host_base::watches::published();
    let bytes = published
        .iter()
        .find(|(open, _)| {
            *open == <be_sdk_api::PreferenceSourcesWatch as be_sdk_api::Watched>::OPEN
        })
        .map(|(_, bytes)| bytes)
        .expect("the preferences are published");
    let sources: be_sdk_api::HostPreferenceSources =
        be_sdk_api::ops::decode(bytes).expect("they read back");
    assert_eq!(sources.system, system);
    assert_eq!(sources.effects, HostEffects::Drawn);
}
