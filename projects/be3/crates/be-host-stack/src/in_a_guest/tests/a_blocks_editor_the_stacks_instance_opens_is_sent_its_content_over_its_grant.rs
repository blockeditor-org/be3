use std::{cell::RefCell, rc::Rc};

use be_block_content::{BlockContent as _, LiveEdit as _};
use be_sdk_api::blocks::guest::Replica;
use be_sdk_api::ops::guest::spawn;
use be_sdk_type_guest::editor::{FromEditor, ToEditor};
use be_type_example_counter::{Counter, CounterContent};
use be_wasm_stack_api::Shown;
use be_wasm_stack_api::ShownBlock;
use be_wasm_stack_api::StagedApp;
use be_wasm_stack_api::StartConfig;
use be_wasm_stack_api::stack::embed as stack;

use super::*;

/// The stack's instance opens a counter block's editor in an app the root spawned (`editor-of`,
/// `open-editor`) and serves it over the grant the root named: the replica the editor makes is
/// sent the block's snapshot. Once the grant is taken back, what the app sent before it is still
/// taken in, then what the stack held for the editor goes.
#[test]
fn a_blocks_editor_the_stacks_instance_opens_is_sent_its_content_over_its_grant() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-editors-{}",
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

    let shown = Shown::Block(ShownBlock {
        block: block.into_bytes(),
        editor: None,
        view_block: None,
    });
    let asked = stack::editor_of(&mut served.connection, shown, None);
    let editor = served.answer(asked).expect("the counter's app edits it");
    assert_eq!(
        (editor.app.as_str(), editor.editor),
        ("be3.counter", COUNTER_EDITOR)
    );
    let asked = stack::editor_of(
        &mut served.connection,
        Shown::Block(ShownBlock {
            block: uuid::Uuid::new_v4().into_bytes(),
            editor: None,
            view_block: None,
        }),
        None,
    );
    assert_eq!(
        served.answer(asked).map(|editor| editor.app),
        Err("no block of that id is listed".to_owned()),
        "a block the stack does not have opens nothing"
    );

    let (opened, mut app) = served.open(block);
    assert_eq!(opened.name, "Counter");

    let sent = Rc::new(RefCell::new(Vec::new()));
    let into = Rc::clone(&sent);
    let replica = app.under(|| {
        let replica = Rc::new(Replica::new(
            block.into_bytes(),
            CounterContent::CONTENT_TYPE.into_bytes(),
        ));
        let mut frames = replica.frames();
        let resend = replica.send(be_sdk_type_api::encode_frame(&FromEditor::Resend));
        spawn(async move {
            let _ = resend.await;
            while let Some(frame) = frames.recv().await {
                into.borrow_mut()
                    .extend(crate::unframe(&frame).and_then(|bytes| ToEditor::decode(&bytes)));
            }
        });
        replica
    });
    let snapshot = || {
        sent.borrow()
            .iter()
            .any(|message| matches!(message, ToEditor::Snapshot(_)))
    };
    app.until(snapshot);

    assert_ne!(served.report("wanted root"), "wanted 0");
    let wanted_by_editor = format!("wanted editor {}", opened.editor);
    assert_ne!(served.report(&wanted_by_editor), "wanted 0");
    app.under(|| {
        let add = CounterContent::encode_operation(&Counter::add(4));
        replica
            .send(be_sdk_type_api::encode_frame(&FromEditor::Operate {
                gesture: None,
                operation: add,
            }))
            .detach();
    });
    app.until(|| true);
    served.take_back("editor", &app);
    assert_eq!(served.report(&format!("count {block} 1 6")), "counted 6");
    while served.report("wanted root") != "wanted 0" {}
    assert_eq!(served.report(&wanted_by_editor), "wanted 0");
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
