use be_host_base::push_device::{self, PushDevice};
use be_wasm_host_types::Lifecycle;

/// Whether this device shows notifications comes to the stack as its platform tells it
/// (`Lifecycle::PushDevice`: under a root, its host through the root), and the stack publishes
/// it to the editors that watch it (`PushDeviceWatch`), as the platform's own handler would.
#[test]
fn the_stack_publishes_whether_the_device_shows_notifications_as_told() {
    assert_eq!(
        push_device::state(),
        PushDevice::Unsupported,
        "until told, it cannot"
    );
    crate::lifecycle(Lifecycle::PushDevice(PushDevice::On));
    assert_eq!(push_device::state(), PushDevice::On);
    crate::lifecycle(Lifecycle::PushDevice(PushDevice::Denied));
    assert_eq!(push_device::state(), PushDevice::Denied);
}
