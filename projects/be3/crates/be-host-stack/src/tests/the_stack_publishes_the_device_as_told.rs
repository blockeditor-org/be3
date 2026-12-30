use be_lib_ui_types::effect::HostEffects;
use be_lib_ui_types::{HostDevice, PreferenceLayer, PushDevice, ThemeKind};
use be_sdk_api::{DeviceWatch, Watched};
use be_wasm_host_types::Lifecycle;

/// What the host says of the device comes to the stack as the root is told it, and the stack
/// publishes it to the editors that watch it: Settings shows the theme a device that sets none
/// has, and whether it shows notifications.
#[test]
fn the_stack_publishes_the_device_as_told() {
    let device = HostDevice {
        system: PreferenceLayer {
            theme: Some(ThemeKind::Light),
            ..Default::default()
        },
        effects: HostEffects::Drawn,
        push: PushDevice::On,
        ..Default::default()
    };
    crate::lifecycle(Lifecycle::Device(device));
    let published = be_host_base::watches::published();
    let (_, bytes) = published
        .iter()
        .find(|(open, _)| *open == DeviceWatch::OPEN)
        .expect("the device is published");
    assert_eq!(be_sdk_api::ops::decode(bytes), Some(device));
}
