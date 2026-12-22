use be_block_content::BlockContent as _;
use be_sdk_api::BlockLocation;
use be_sdk_api::blocks::guest::create_block;
use be_type_example_counter::CounterContent;
use be_wasm_stack_api::stack::embed as stack;
use be_wasm_stack_api::{PlacedAfter, Shown, ShownBlock, StagedApp, StartConfig};

use super::*;

/// An editor makes a block and places it at once: what makes it goes to the stack, and what
/// places it to the root, so the root may ask which app edits the block before the stack heard
/// it is made. The placement names the call that made it, which the stack takes first; a block it
/// does not know then is refused.
#[test]
fn a_block_placed_as_it_is_made_opens_once_the_stack_took_it() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-placed-{}",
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
            id: "be3.counter".to_owned(),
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
    let (opened, mut app) = served.open(block);

    let placed = uuid::Uuid::new_v4();
    let made = app.under(|| {
        let made = create_block(
            placed.into_bytes(),
            CounterContent::CONTENT_TYPE.into_bytes(),
            BlockLocation::Block(block.into_bytes()),
            Default::default(),
            None,
            false,
        );
        let op = made.op();
        made.detach();
        op
    });
    let after = Some(PlacedAfter {
        instance: INSTANCE,
        editor: opened.editor,
        op: made,
    });
    let shown = |block: uuid::Uuid| {
        Shown::Block(ShownBlock {
            block: block.into_bytes(),
            editor: None,
            view_block: None,
        })
    };
    // What makes the block has yet to leave the app as the stack takes this in.
    let asked = stack::editor_of(&mut served.connection, shown(placed), after.clone());
    served.report("running");
    assert!(
        !served.completed.contains_key(&asked.op()),
        "it waits for the call the placement names"
    );
    app.until(|| true);
    let editor = served.answer(asked).expect("the block is made by then");
    assert_eq!(editor.editor, COUNTER_EDITOR);

    let asked = stack::editor_of(&mut served.connection, shown(uuid::Uuid::new_v4()), after);
    assert_eq!(
        served.answer(asked).map(|editor| editor.app),
        Err("no block of that id is listed".to_owned())
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
