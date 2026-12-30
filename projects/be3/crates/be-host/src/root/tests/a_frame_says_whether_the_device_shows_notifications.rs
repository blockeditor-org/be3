use std::rc::Rc;
use std::time::Duration;

use be_host_base::{host_state::HostStateStore, push_device};
use be_lib_ui_types::PushDevice;

use crate::host_platform::Platform;
use crate::root::RootShell;

/// Every frame the host asks of its root says whether the device shows notifications, as the
/// handler the platform installed keeps it: a root that starts late, or anew, hears it too.
#[test]
fn a_frame_says_whether_the_device_shows_notifications() {
    let core = Platform::new(HostStateStore::open(":memory:").expect("the host state opens"));
    let shell = RootShell::new("no root".to_owned(), core, Rc::default());
    let context = beui::native::Context::new(beui_host::native::SkrifaFonts::default());
    let said = || {
        let request = shell.request_in(&context, Duration::ZERO, Vec::new());
        request.device.push
    };
    assert_eq!(said(), PushDevice::Unsupported);
    for state in [PushDevice::Off, PushDevice::On, PushDevice::Denied] {
        push_device::set_state(state);
        assert_eq!(said(), state);
        assert_eq!(said(), state, "every frame, not once");
    }
}
