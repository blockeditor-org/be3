use be_wasm_stack_api::stack::embed as stack;
use be_wasm_stack_api::{CoreCommand, Shown, ShownBlock, StagedApp, StartConfig};

use super::*;

/// A local account's blocks have no live session, so no device hosts them: an editor the stack's
/// instance opened on a counter, whose app has a host component, makes it want none run
/// (`headless`), nothing it did not list opens (`open-headless`), and nothing is kept hosting
/// (`core-view.hosting`) for a stop to let go of (`stop-hosting`).
#[test]
fn the_stacks_instance_runs_no_host_component_for_a_local_accounts_block() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-hosting-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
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
    let block = uuid::Uuid::new_v4();
    assert_eq!(served.report(&format!("count {block} 0 0")), "counted 0");
    let shown = Shown::Block(ShownBlock {
        block: block.into_bytes(),
        editor: None,
        view_block: None,
    });
    let opening = stack::open_editor(&mut served.connection, INSTANCE, shown);
    served.answer(opening).expect("the editor opens");

    let asked = stack::headless(&mut served.connection, 0);
    let headless = served.answer(asked);
    assert_ne!(headless.generation, 0);
    assert_eq!(headless.editors, Vec::new(), "nothing to host");
    let asked = stack::open_headless(&mut served.connection, INSTANCE + 1, 1);
    assert!(served.answer(asked).is_err(), "nothing unlisted opens");

    let stop = stack::ask_core(
        &mut served.connection,
        CoreCommand::StopHosting(block.into_bytes()),
    );
    served.answer(stop);
    let asked = stack::core(&mut served.connection, 0);
    assert_eq!(served.answer(asked).hosting, Vec::new());
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
