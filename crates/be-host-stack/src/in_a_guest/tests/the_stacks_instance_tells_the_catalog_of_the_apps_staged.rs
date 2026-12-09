use be_wasm_stack_api::stack::embed as stack;
use be_wasm_stack_api::{StagedApp, StartConfig};

use super::*;

/// The stack's instance tells the catalog of the apps it was started with (`block-types`): each
/// app found staged, and their block types as an app is told them, to which a root adds its
/// host's program editors. Asked again at its generation, it waits for a change.
#[test]
fn the_stacks_instance_tells_the_catalog_of_the_apps_staged() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-catalog-{}",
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
    let started = stack::start(&mut served.connection, config);
    served.answer(started);

    let asked = stack::block_types(&mut served.connection, 0);
    let catalog = served.answer(asked);
    assert_ne!(catalog.generation, 0, "a catalog is never generation 0");
    let ids: Vec<&str> = catalog.apps.iter().map(|app| app.id.as_str()).collect();
    assert_eq!(ids, vec!["be3.counter"], "the app found staged");
    let told: be_sdk_api::Catalog =
        be_sdk_api::ops::decode(&catalog.catalog).expect("the catalog decodes");
    let counter = uuid::Uuid::parse_str("636f756e-7465-722d-626c-6f636b2d0001").unwrap();
    assert!(
        told.types
            .iter()
            .any(|descriptor| descriptor.block_type == *counter.as_bytes()),
        "its block type, as an app is told it"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
