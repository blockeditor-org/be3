use be_wasm_stack_api::{StartConfig, stack::embed as stack};

use super::*;

/// The stack's instance answers the input remaps it holds (`remap-run`) at once for generation
/// 0: unread while the input settings have no layer block to read, as a new profile's have none,
/// so the root hands the host nothing and it keeps running what it ran.
#[test]
fn the_stacks_instance_leaves_the_remaps_unread_while_the_input_settings_have_no_block() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-remaps-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let config = StartConfig {
        dev_workspace: Some(be_wasm_stack_api::DevWorkspace::default()),
        device: be_wasm_stack_api::DeviceClass::Desktop,
        desktop: false,
        device_name: "Desktop".to_owned(),
        apps: Vec::new(),
        build: None,
        utc_offset: 0,
    };
    let mut served = Served::new(directory.clone());
    start_and_open(&mut served, config);

    let watched = stack::remap_run(&mut served.connection, 0);
    let held = served.answer(watched);
    assert_ne!(held.generation, 0, "an answer counts from one");
    assert!(!held.read, "no input settings block is read");
    assert_eq!(held.run, None);
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
