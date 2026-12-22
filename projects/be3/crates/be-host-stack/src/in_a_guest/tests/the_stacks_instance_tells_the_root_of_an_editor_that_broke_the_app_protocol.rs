use be_wasm_stack_api::StagedApp;
use be_wasm_stack_api::StartConfig;
use be_wasm_stack_api::stack::embed as stack;

use super::*;

/// An app whose editor the stack's instance serves sends frames that are not the app protocol:
/// the instance serves the editor no more and tells the root of the app (`editor-asks.broken`),
/// which stops it.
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
            id: "be3.counter".to_owned(),
            manifest: COUNTER_APP.to_owned(),
            type_module_tag: Some([9; 32]),
        }],
        build: None,
        utc_offset: 0,
    };
    let mut served = Served::new(directory.clone());
    start_and_open(&mut served, config);
    assert_eq!(served.report(&format!("count {block} 1 1")), "counted 1");
    let (_, app) = served.open(block);
    app.sends(vec![0xff, 0xfe, 0xfd]);
    let mut seen = 0;
    let broken = loop {
        let asked = stack::editor_asks(&mut served.connection, seen);
        let asks: be_wasm_stack_api::EditorAsks = served.answer(asked);
        if !asks.broken.is_empty() {
            break asks.broken;
        }
        seen = asks.generation;
    };
    assert_eq!(broken.len(), 1, "{broken:?}");
    assert_eq!(broken[0].instance, INSTANCE);
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
