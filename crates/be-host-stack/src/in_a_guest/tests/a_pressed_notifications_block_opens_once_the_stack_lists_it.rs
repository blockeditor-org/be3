use be_wasm_stack_api::{StagedApp, StartConfig};
use be_wasm_stack_api::stack::embed as stack;

use super::*;

/// A notification the person pressed opens its block (`open-pushed`) once the stack running in
/// its organization lists it, as the session's editor would show it: answered once it opened.
#[test]
fn a_pressed_notifications_block_opens_once_the_stack_lists_it() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-pressed-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let config = StartConfig {
        dev_workspace: Some(be_wasm_stack_api::DevWorkspace::default()),
        device: be_wasm_stack_api::DeviceClass::Desktop,
        desktop: false,
        device_name: "Desktop".to_owned(),
        apps: vec![StagedApp {
            name: "counter/manifest.json".to_owned(),
            manifest: COUNTER_APP.to_owned(),
            type_module_tag: Some([9; 32]),
        }],
        build: None,
        utc_offset: 0,
    };
    let mut served = Served::new(directory.clone());
    start_and_open(&mut served, config);
    let running = served.report("running");
    let organization: uuid::Uuid = running
        .strip_prefix("running ")
        .and_then(|id| id.parse().ok())
        .unwrap_or_else(|| panic!("the stack runs in an organization: {running}"));
    let block = uuid::Uuid::new_v4();
    assert_eq!(served.report(&format!("count {block} 0 0")), "counted 0");

    let opening = stack::open_pushed(
        &mut served.connection,
        organization.into_bytes(),
        block.into_bytes(),
    );
    assert_eq!(
        served.answer(opening),
        Ok(()),
        "the block the stack lists in its organization opens"
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
