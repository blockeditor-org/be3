use std::{cell::Cell, cell::RefCell, rc::Rc};

use be_block_content::BlockContent as _;
use be_sdk_api::blocks::guest::Replica;
use be_sdk_api::ops::guest::{Executor, Serve, spawn, with_parent};
use be_sdk_app_host::wire::Wire;
use be_sdk_type_guest::editor::{FromEditor, ToEditor};
use be_type_example_counter::CounterContent;
use be_wasm_stack_api::Shown;
use be_wasm_stack_api::ShownBlock;
use be_wasm_stack_api::StagedApp;
use be_wasm_stack_api::StartConfig;
use be_wasm_stack_api::stack::embed as stack;

use super::*;

/// The stack's instance opens a counter block's editor in an app the root spawned
/// (`editor-of`, `open-editor`) and serves it through the root: the replica the editor makes
/// is sent the block's snapshot, as be-host serves an editor a root embeds; once the root lets
/// go of the instance (`let-go`), what the stack held for the editor goes.
#[test]
fn a_blocks_editor_the_stacks_instance_opens_is_sent_its_content_through_the_root() {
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
    let asked = stack::editor_of(&mut served.connection, shown.clone());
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
    );
    assert_eq!(
        served.answer(asked).map(|editor| editor.app),
        Err("no block of that id is listed".to_owned()),
        "a block the stack does not have opens nothing"
    );

    let opening = stack::open_editor(&mut served.connection, INSTANCE, shown);
    let opened = served.answer(opening).expect("the editor opens");
    assert_eq!(opened.name, "Counter");

    let editor = Rc::new(Cell::new(None));
    let started = Rc::clone(&editor);
    let mut root = Root {
        wire: Wire::default(),
        // The app: the editor, which the stack opens under nothing, and what it tells the
        // editor after (`editor.hear`), which it starts under it.
        app: Executor::new(Box::new(move |_, op| {
            if op.parent.is_none() {
                started.set(Some(op.op));
            }
            Serve::Resource {
                instance: Rc::new(()),
                on_drop: Box::new(|| Box::pin(async {})),
            }
        })),
    };
    root.exchange(&mut served, opened.frames);
    while root.exchange(&mut served, Vec::new()) {}
    let editor = editor
        .get()
        .expect("the app was sent the editor the stack opened");

    let sent = Rc::new(RefCell::new(Vec::new()));
    let into = Rc::clone(&sent);
    root.app.enter(|| {
        let replica = with_parent(editor, || {
            Replica::new(
                block.into_bytes(),
                CounterContent::CONTENT_TYPE.into_bytes(),
            )
        });
        let mut frames = replica.frames();
        let resend = replica.send(be_sdk_type_api::encode_frame(&FromEditor::Resend));
        spawn(async move {
            let _held = replica;
            let _ = resend.await;
            while let Some(frame) = frames.recv().await {
                into.borrow_mut()
                    .extend(crate::unframe(&frame).and_then(|bytes| ToEditor::decode(&bytes)));
            }
        });
    });
    let snapshot = || {
        sent.borrow()
            .iter()
            .any(|message| matches!(message, ToEditor::Snapshot(_)))
    };
    while root.exchange(&mut served, Vec::new()) {}
    while !snapshot() {
        let relayed = root.take_relayed(&mut served);
        root.exchange(&mut served, relayed);
        while root.exchange(&mut served, Vec::new()) {}
    }

    // The root lets go of its instance (it stopped): the stack drops what it held for the
    // editor, the blocks it listed for it and for the root.
    assert_ne!(served.report("wanted root"), "wanted 0");
    let wanted_by_editor = format!("wanted editor {}", opened.editor);
    assert_ne!(served.report(&wanted_by_editor), "wanted 0");
    let let_go = stack::let_go(&mut served.connection, INSTANCE);
    served.answer(let_go);
    assert_eq!(served.report("wanted root"), "wanted 0");
    assert_eq!(served.report(&wanted_by_editor), "wanted 0");
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
