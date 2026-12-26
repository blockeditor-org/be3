use be_lib_ui_types::InputConfig;
use be_wasm_stack_api::{SessionSettings, StartConfig, stack::embed as stack};

use super::*;

/// The stack's instance answers what the settings have the device do (`device-settings`) with the
/// defaults for a kind no block holds, as a new computer's profile holds none.
#[test]
fn a_kind_of_settings_no_block_holds_is_the_defaults() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-default-settings-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let config = StartConfig {
        dev_workspace: Some(be_wasm_stack_api::DevWorkspace::default()),
        device: be_wasm_stack_api::DeviceClass::Desktop,
        desktop: false,
        device_name: "Desktop".to_owned(),
        background: false,
        apps: Vec::new(),
        build: None,
    };
    let mut served = Served::new(directory.clone());
    start_and_open(&mut served, config);

    let mut seen = 0;
    let settings = loop {
        let watched = stack::device_settings(&mut served.connection, seen);
        let settings = served.answer(watched);
        assert_ne!(settings.generation, seen, "an answer counts on");
        if settings.input.is_some() && settings.display.is_some() {
            break settings;
        }
        seen = settings.generation;
    };
    assert_eq!(settings.input, Some(InputConfig::default()));
    let session = settings.display.expect("the display settings are read");
    assert_eq!(
        session,
        SessionSettings::default(),
        "a root goes by the same before it reads any"
    );
    assert!(
        session.displays_off_after.is_some() && session.lock_after.is_some(),
        "an idle session turns its displays off and locks unless told otherwise"
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
