use be_wasm_stack_api::Shown;
use be_wasm_stack_api::ShownBlock;
use be_wasm_stack_api::StagedApp;
use be_wasm_stack_api::StartConfig;
use be_wasm_stack_api::stack::embed as stack;

use super::*;

/// An app whose editor the stack's instance serves sends frames that are not the app protocol:
/// the instance serves its editors no more and tells the root, among what it relays
/// (`forwarded`'s `broke`), so the root stops the app.
#[test]
fn the_stacks_instance_tells_the_root_of_an_editor_that_broke_the_app_protocol() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-broke-{}",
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
        utc_offset: 0,
    };
    let mut served = Served::new(directory.clone());
    start_and_open(&mut served, config);
    assert_eq!(served.report(&format!("count {block} 1 1")), "counted 1");
    let shown = Shown::Block(ShownBlock {
        block: block.into_bytes(),
        editor: None,
        view_block: None,
    });
    let opening = stack::open_editor(&mut served.connection, INSTANCE, shown);
    served.answer(opening).expect("the editor opens");

    let forward = stack::forward(
        &mut served.connection,
        INSTANCE,
        vec![vec![0xff, 0xfe, 0xfd]],
    );
    served.answer(forward);
    let forwarded = stack::forwarded(&mut served.connection);
    let relayed: Vec<be_wasm_stack_api::RelayedFrames> = served.answer(forwarded);
    assert!(
        relayed
            .iter()
            .any(|app| app.instance == INSTANCE && app.broke.is_some()),
        "the root hears the app broke the protocol: {relayed:?}"
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
