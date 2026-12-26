use be_wasm_stack_api::{StagedApp, StartConfig, stack::embed as stack};

use super::*;

/// How the stack stands (`in-step`) is counted only while someone asks: who asks afresh, after no
/// one did for a while, hears how it stands now, not how it stood when it was last asked.
#[test]
fn the_stacks_instance_asked_anew_how_it_stands_says_how_it_stands_now() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-asked-anew-{}",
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
        background: false,
        apps: vec![StagedApp {
            id: "be3.counter".to_owned(),
            manifest: COUNTER_APP.to_owned(),
        }],
        build: None,
    };

    let mut served = Served::new(directory.clone());
    start_and_open(&mut served, config);
    let mut said = {
        let asked = stack::in_step(&mut served.connection, 0);
        served.answer(asked)
    };
    while !said.busy.is_empty() {
        let asked = stack::in_step(&mut served.connection, said.generation);
        said = served.answer(asked);
    }

    // No one asks while the block is edited.
    assert_eq!(served.report(&format!("count {block} 1 1")), "counted 1");
    let asked = stack::in_step(&mut served.connection, 0);
    let anew = served.answer(asked);
    assert!(
        anew.generation > said.generation,
        "it was counted anew, got {anew:?} after {said:?}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
