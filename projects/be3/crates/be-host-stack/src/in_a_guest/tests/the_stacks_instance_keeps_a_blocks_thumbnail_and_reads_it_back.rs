use be_wasm_stack_api::stack::embed as stack;
use be_wasm_stack_api::{
    DrawnThumbnail, Given, GivenOf, IntrinsicSize, OpenedIn, StagedApp, StartConfig,
};

use super::*;

/// The stack's instance reads a block's thumbnail (`thumbnail`): none kept yet, it answers the
/// content the block's head holds, which a picture is drawn from; one kept from that content
/// (`keep-thumbnail`), it answers as current, with the picture and the app that drew it.
#[test]
fn the_stacks_instance_keeps_a_blocks_thumbnail_and_reads_it_back() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-thumbnail-{}",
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
        background: false,
        apps: vec![StagedApp {
            id: "be3.counter".to_owned(),
            manifest: COUNTER_APP.to_owned(),
        }],
        build: None,
    };
    start_and_open(&mut served, config);
    let block = uuid::Uuid::new_v4();
    // Made and read, with no edit: one not sealed yet keeps no thumbnail, which would land
    // under it.
    assert_eq!(served.report(&format!("count {block} 0 0")), "counted 0");

    let asked = stack::thumbnail(&mut served.connection, block, true);
    let read = served.answer(asked).expect("the block is on this device");
    assert_eq!(read.kept, None, "a block drawn by nothing yet has none");
    let source = read.source;
    assert!(!source.is_empty(), "the counter has content to draw");

    let picture = b"a picture of the counter".to_vec();
    let given = vec![Given {
        of: GivenOf::Other,
        was: Vec::new(),
    }];
    let intrinsic = Some(IntrinsicSize {
        width: 640,
        height: 480,
    });
    let drawn = DrawnThumbnail {
        app: "be3.counter".to_owned(),
        source: source.clone(),
        given: given.clone(),
        light: true,
        width: 4,
        height: 3,
        intrinsic,
        empty: true,
    };
    // What an editor drew may show what it was given, which only one open is known for.
    let asks = |served: &mut Served, editor| {
        let editor = OpenedIn {
            instance: INSTANCE,
            editor,
        };
        let asked = stack::given(&mut served.connection, vec![editor], given.clone());
        served.answer(asked)
    };
    let refused = asks(&mut served, 99).expect_err("none such is open");
    assert_eq!(refused, "an editor that drew it is closed");
    let (opened, _app) = served.open_for(block, true);
    assert_eq!(asks(&mut served, opened.editor), Ok(given.clone()));
    let keep = stack::keep_thumbnail(&mut served.connection, block, drawn, picture.clone());
    assert_eq!(served.answer(keep), Ok(()));

    let asked = stack::thumbnail(&mut served.connection, block, true);
    let read = served.answer(asked).expect("the block is on this device");
    let kept = read.kept.expect("the thumbnail kept is read back");
    assert_eq!(kept.picture, picture);
    assert!(kept.current, "it shows the content it was drawn from");
    assert_eq!(kept.app, "be3.counter");
    assert!(kept.light);
    assert_eq!(kept.intrinsic, intrinsic);
    assert!(kept.empty);
    assert_eq!(kept.given, given, "what it was drawn from");
    assert_eq!(read.source, source);
    let _ = std::fs::remove_dir_all(&directory);
}
