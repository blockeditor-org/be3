use beui::native::Context;
use beui_host::native::SkrifaFonts;

use super::*;

/// The root's Delete (`ask-host`'s `delete-device-data`) closes the window, and what the host
/// and the instances it granted files keep goes once it stopped them, not under them.
#[test]
fn deleting_the_devices_data_leaves_none_of_it_once_the_host_stops() {
    let directory =
        std::env::temp_dir().join(format!("be-host-delete-device-data-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let granted = directory.join(be_host_root::GRANTED_FILES);
    std::fs::create_dir_all(granted.join("stack")).expect("the granted files are made");
    std::fs::write(granted.join("stack/accounts"), "keys").expect("a file is kept");
    let mut platform = Platform::open(directory.clone()).expect("the platform opens");
    let state = directory.join(host_state::HOST_STATE_FILE);
    assert!(state.exists());
    let context = Context::new(SkrifaFonts::default());

    let output = context.run(|context| {
        platform.ask_host(context, be_wasm_root_api::HostCommand::DeleteDeviceData);
    });
    assert!(output.close_requested);
    assert!(state.exists() && granted.exists());

    platform.stop_platform();
    assert!(!state.exists() && !granted.exists());
    let _ = std::fs::remove_dir_all(&directory);
}
