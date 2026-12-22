use be_wasm_stack_api::{StagedApp, StartConfig, SyncState, stack::embed as stack};

use super::*;

/// The stack's instance serves `be3:stack`: started for a local account with the counter app,
/// it says an edit is unsaved and then saved (`saving`), and a stop made while one is unsaved
/// answers once the stack kept it on the device, where the next instance finds it.
#[test]
fn the_stacks_instance_says_whether_changes_are_saved_and_keeps_them_as_it_stops() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-saving-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let block = uuid::Uuid::new_v4();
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
        utc_offset: 3600,
    };

    let mut served = Served::new(directory.clone());
    start_and_open(&mut served, config.clone());
    // What the instance made as the organization opened (the account's files, a device
    // profile, a session) is saved on this device first, which is all a local account's sync.
    let saving = stack::saving(&mut served.connection, 0);
    let mut first = served.answer(saving);
    while first.unsaved {
        let saving = stack::saving(&mut served.connection, first.generation);
        first = served.answer(saving);
    }
    assert_eq!(
        first.sync,
        SyncState::Saved,
        "a local account is saved on this device"
    );

    // Watched while the count is made and kept, each watch asked as the last is answered.
    served.command(&format!("count {block} 2 2"));
    let mut seen = vec![first.clone()];
    while !(seen.iter().any(|saving| saving.unsaved)
        && seen.last().is_some_and(|last| !last.unsaved))
    {
        let saving = stack::saving(&mut served.connection, seen.last().unwrap().generation);
        seen.push(served.answer(saving));
    }
    assert!(
        seen.windows(2)
            .all(|pair| pair[1].generation > pair[0].generation),
        "each change is a generation of its own, got {seen:?}"
    );
    assert_eq!(served.next_report(), "counted 2");

    assert_eq!(served.report(&format!("count {block} 3 5")), "counted 5");
    let stopped = stack::stop(&mut served.connection);
    let left: be_wasm_stack_api::StackStopped = served.answer(stopped);
    assert_eq!(left, Default::default(), "nothing is lost");
    drop(served);

    // Stopped in the step that made an edit, which waits for the counter's type module to start
    // in the new instance: the stop answers once the stack kept it.
    let mut again = Served::new(directory.clone());
    start_and_open(&mut again, config.clone());
    let stopped = stack::stop(&mut again.connection);
    again.command(&format!("count {block} 4 9"));
    let left: be_wasm_stack_api::StackStopped = again.answer(stopped);
    assert_eq!(left, Default::default(), "nothing is lost");
    drop(again);

    let mut last = Served::new(directory.clone());
    start_and_open(&mut last, config);
    assert_eq!(
        last.report(&format!("count {block} 0 9")),
        "counted 9",
        "what each stop found unsaved was kept on the device"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
