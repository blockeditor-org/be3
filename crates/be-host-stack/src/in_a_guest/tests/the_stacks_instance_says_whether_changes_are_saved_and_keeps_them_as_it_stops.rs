use be_wasm_stack_api::{Account, StagedApp, StartConfig, SyncState, embed::exports::stack};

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
    let organization = uuid::Uuid::new_v4();
    let block = uuid::Uuid::new_v4();
    let config = StartConfig {
        account: Account {
            local: true,
            server_url: String::new(),
            token: String::new(),
            account: *uuid::Uuid::from_u128(1).as_bytes(),
            organization: *organization.as_bytes(),
            identity: [7; 32],
            display_name: "Guest".to_owned(),
            email: "guest@example.com".to_owned(),
        },
        apps: vec![StagedApp {
            name: "counter/manifest.json".to_owned(),
            manifest: COUNTER_APP.to_owned(),
            type_module_tag: Some([9; 32]),
        }],
        build: None,
        utc_offset: 3600,
    };

    let mut served = Served::new(directory.clone());
    let started = stack::start(&mut served.connection, config.clone());
    served.answer(started);
    let saving = stack::saving(&mut served.connection, 0);
    let first = served.answer(saving);
    assert!(!first.unsaved, "nothing is unsaved yet, got {first:?}");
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
    served.answer(stopped);
    drop(served);

    // Stopped in the step that made an edit, which waits for the counter's type module to start
    // in the new instance: the stop answers once the stack kept it.
    let mut again = Served::new(directory.clone());
    let started = stack::start(&mut again.connection, config.clone());
    again.answer(started);
    let stopped = stack::stop(&mut again.connection);
    again.command(&format!("count {block} 4 9"));
    again.answer(stopped);
    drop(again);

    let mut last = Served::new(directory.clone());
    let started = stack::start(&mut last.connection, config);
    last.answer(started);
    assert_eq!(
        last.report(&format!("count {block} 0 9")),
        "counted 9",
        "what each stop found unsaved was kept on the device"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
