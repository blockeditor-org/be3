use super::*;

/// A host component the hosts start through the instance's runner is listed for the root to
/// run (`Headless::listed`), starting until the root opens it in an app it spawned (`open`),
/// then ready and counted among the components that run; one closed is listed no more, and
/// what the hosts say the device hosts its editors are told.
#[test]
fn a_host_component_the_hosts_start_is_listed_until_the_root_opens_it() {
    let app = Arc::new(be_sdk_manifest::AppManifest {
        identity: be_sdk_descriptors::AppIdentity {
            id: "be3.counter".to_owned(),
            name: "Counter".to_owned(),
            version: "0.1.0".to_owned(),
        },
        editors: Vec::new(),
        block_types: Vec::new(),
        entry_point: "counter.wasm".to_owned(),
        network: Vec::new(),
        extensions: Vec::new(),
        block_agents: false,
        sharing: false,
        hosts: Vec::new(),
        workers: Vec::new(),
        root: false,
        stack: false,
    });
    let block = EditorBlock {
        id: Uuid::from_u128(1),
        block_type: Uuid::from_u128(2),
        view_block: None,
    };
    let host = Uuid::from_u128(3);
    let mut headless = Headless::default();
    let mut served = be_lib_stable_hash::HashMap::default();
    let (mut last_editor, hosting) = (4, Hosting::default());
    let make = |app: &AppManifest| {
        Forwarded::with_host(
            app,
            InstanceHost::new(
                0,
                Raised::default(),
                Hosting::default(),
                Default::default(),
                Default::default(),
            ),
        )
    };
    let catalog = Arc::new(crate::serving::AppCatalog::of(&[]));

    let instance = {
        let mut runner = Runner {
            editing: Vec::new(),
            headless: &mut headless,
            served: &mut served,
            last_editor: &mut last_editor,
            hosting: &hosting,
        };
        let instance = runner.next_instance();
        assert_eq!(
            instance,
            EditorInstanceId(5),
            "counted on from the editors' ids"
        );
        assert!(matches!(
            runner.open(&app, host, block, instance),
            Opening::Starting
        ));
        runner.set_hosting(block.id, be_sdk_api::blocks::HostingHere::Yes);
        instance
    };
    assert_eq!(
        headless.listed(),
        [be_wasm_stack_api::HeadlessEditor {
            key: 5,
            app: "be3.counter".to_owned(),
            module: "counter.wasm".to_owned(),
            role: be_wasm_stack_api::HeadlessRole::Host {
                block: block.id.into_bytes(),
                host: host.into_bytes(),
            },
        }]
    );
    assert_eq!(
        hosting.borrow().get(&block.id),
        Some(&be_sdk_api::blocks::HostingHere::Yes)
    );

    let opened = headless
        .open(&mut served, 9, 5, Uuid::nil(), &catalog, make)
        .expect("the root opens it");
    assert_eq!((opened.editor, opened.name.as_str()), (5, "Counter"));
    assert!(
        headless
            .open(&mut served, 9, 5, Uuid::nil(), &catalog, make)
            .is_err()
    );
    let mut runner = Runner {
        editing: Vec::new(),
        headless: &mut headless,
        served: &mut served,
        last_editor: &mut last_editor,
        hosting: &hosting,
    };
    assert!(matches!(
        runner.open(&app, host, block, instance),
        Opening::Ready
    ));
    assert_eq!(runner.editing_and_hosting().1, [instance], "it runs");
    runner.close(&app, instance);
    runner.set_hosting(block.id, be_sdk_api::blocks::HostingHere::No);
    drop(runner);
    assert!(headless.listed().is_empty());
    assert!(hosting.borrow().is_empty());

    // One whose app the root says failed fails to open, which the hosts take as failed.
    let mut runner = Runner {
        editing: Vec::new(),
        headless: &mut headless,
        served: &mut served,
        last_editor: &mut last_editor,
        hosting: &hosting,
    };
    let again = runner.next_instance();
    assert!(matches!(
        runner.open(&app, host, block, again),
        Opening::Starting
    ));
    drop(runner);
    headless.failed(again.0, "it broke".to_owned());
    let mut runner = Runner {
        editing: Vec::new(),
        headless: &mut headless,
        served: &mut served,
        last_editor: &mut last_editor,
        hosting: &hosting,
    };
    assert!(matches!(
        runner.open(&app, host, block, again),
        Opening::Failed
    ));
    drop(runner);

    // Nor does one open in a root's instance that runs another app.
    let other = Arc::new(be_sdk_manifest::AppManifest {
        identity: be_sdk_descriptors::AppIdentity {
            id: "be3.other".to_owned(),
            ..app.identity.clone()
        },
        ..(*app).clone()
    });
    let mut runner = Runner {
        editing: Vec::new(),
        headless: &mut headless,
        served: &mut served,
        last_editor: &mut last_editor,
        hosting: &hosting,
    };
    let elsewhere = runner.next_instance();
    runner.open(&other, host, block, elsewhere);
    drop(runner);
    assert!(
        headless
            .open(&mut served, 9, elsewhere.0, Uuid::nil(), &catalog, make)
            .is_err(),
        "the root's instance 9 runs the counter"
    );
}
