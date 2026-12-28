use be_wasm_stack_api::stack::embed as stack;
use be_wasm_stack_api::{StagedApp, StartConfig};

use super::*;

/// A pressed notification whose block the stack never lists is answered as not opened once
/// `PRESSED_PATIENCE` is over on the clock the instance is given.
#[test]
fn a_pressed_notifications_block_never_listed_is_answered_as_not_opened() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-never-listed-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let config = StartConfig {
        dev_workspace: Some(be_wasm_stack_api::DevWorkspace::default()),
        device: be_wasm_stack_api::DeviceClass::Desktop,
        desktop: false,
        device_name: "Desktop".to_owned(),
        background: false,
        apps: vec![StagedApp {
            id: "be3.counter".to_owned(),
            manifest: COUNTER_APP.to_owned(),
        }],
        build: None,
    };
    let mut served = Served::new(directory.clone());
    start_and_open(&mut served, config);
    let running = served.report("running");
    let organization: uuid::Uuid = running
        .strip_prefix("running ")
        .and_then(|id| id.parse().ok())
        .unwrap_or_else(|| panic!("the stack runs in an organization: {running}"));
    let block = uuid::Uuid::new_v4();
    let pressed = be_wasm_host::Clock::origin() + Duration::from_nanos(served.clock.now());
    served.clock.hold(Some(pressed));

    let opening = stack::open_pushed(
        &mut served.connection,
        organization.into_bytes(),
        block.into_bytes(),
    );
    // The guest took the call once it answered what was sent after it.
    served.report("running");
    assert!(!served.completed.contains_key(&opening.op()));

    let patience = be_wasm_stack_api::PRESSED_PATIENCE;
    served.clock.hold(Some(pressed + patience));
    assert_eq!(
        served.answer(opening),
        Err("the notification's block did not open in time".to_owned())
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
