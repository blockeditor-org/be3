use be_wasm_stack_api::stack::embed as stack;
use be_wasm_stack_api::{StagedApp, StartConfig};

use super::*;

/// The stack's instance finds the blocks quick open offers (`find-blocks`): with nothing typed,
/// every block its graph holds that an app's editor shows, named after itself else its type; with
/// text, those whose names match it.
#[test]
fn the_stacks_instance_finds_blocks_for_quick_open() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-find-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let mut served = Served::new(directory.clone());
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
    start_and_open(&mut served, config);
    let block = uuid::Uuid::new_v4();
    assert_eq!(served.report(&format!("count {block} 1 1")), "counted 1");

    let found = |served: &mut Served, text: &str| -> Vec<uuid::Uuid> {
        let asked = stack::find_blocks(&mut served.connection, text.to_owned());
        served
            .answer(asked)
            .into_iter()
            .map(|found| uuid::Uuid::from_bytes(found.block))
            .collect()
    };
    assert!(
        found(&mut served, "").contains(&block),
        "the counter is offered with nothing typed"
    );
    assert!(
        found(&mut served, "coun").contains(&block),
        "and by its type's name"
    );
    assert!(
        !found(&mut served, "zzzz").contains(&block),
        "but not for a name it does not match"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
