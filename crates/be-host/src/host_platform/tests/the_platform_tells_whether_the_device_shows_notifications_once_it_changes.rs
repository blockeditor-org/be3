use be_host_base::push_device::{self, PushDevice};

use super::*;

/// The platform tells the block stack it runs (be-host's own, or under a root the stack's
/// instance, through the root) whether the device shows notifications once that changes, as
/// the handler it installed keeps it: once each change, nothing while it stays.
#[test]
fn the_platform_tells_whether_the_device_shows_notifications_once_it_changes() {
    let mut platform =
        Platform::new(HostStateStore::open(":memory:").expect("the host state opens"));
    assert!(
        platform.take_told().is_empty(),
        "it cannot, as the stack takes it until told"
    );
    push_device::set_state(PushDevice::Off);
    assert_eq!(
        platform.take_told(),
        [Lifecycle::PushDevice(PushDevice::Off)]
    );
    assert!(platform.take_told().is_empty(), "told once");
    push_device::set_state(PushDevice::On);
    assert_eq!(
        platform.take_told(),
        [Lifecycle::PushDevice(PushDevice::On)]
    );
}
