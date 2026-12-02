use std::{cell::Cell, cell::RefCell, rc::Rc};

use be_block_content::BlockContent as _;
use be_sdk_api::blocks::guest::Replica;
use be_sdk_api::ops::guest::{Executor, Serve, spawn, with_parent};
use be_sdk_app_host::wire::Wire;
use be_sdk_type_guest::editor::{FromEditor, ToEditor};
use be_type_example_counter::CounterContent;
use be_wasm_stack_api::Account;
use be_wasm_stack_api::RelayedFrames;
use be_wasm_stack_api::Shown;
use be_wasm_stack_api::ShownBlock;
use be_wasm_stack_api::StagedApp;
use be_wasm_stack_api::StartConfig;
use be_wasm_stack_api::stack::embed as stack;

use super::*;

/// The root's instance the editor opens in.
const INSTANCE: u64 = 7;

/// The counter's editor, as its manifest names it.
const COUNTER_EDITOR: [u8; 16] =
    *uuid::Uuid::from_u128(0x1c13640d_d444_4406_b19b_3fa0c75a073a).as_bytes();

/// Passes frames between the app, the root's wire and the stack's instance until none moves:
/// what the app sends on the editor's ops the root forwards (`forward`), and what the stack
/// answers (`forwarded`) it relays to the app unread.
struct Root {
    wire: Wire,
    app: Executor,
}

impl Root {
    /// Moves what is waiting: the stack's answers to the app, the app's frames to the stack.
    /// Whether anything moved.
    fn exchange(&mut self, served: &mut Served, relayed: Vec<Vec<u8>>) -> bool {
        self.wire
            .relay_forwarded(relayed)
            .expect("the stack's frames decode");
        let mut items = Vec::new();
        self.app
            .step(self.wire.take_outbound(), &mut items)
            .expect("the root's frames decode");
        let mut heard = Vec::new();
        for item in &items {
            self.wire
                .receive(item, &mut heard)
                .expect("the app's frames decode");
        }
        assert!(heard.is_empty(), "the root hears nothing of the editor");
        let frames = self.wire.take_forwarded();
        let moved = !items.is_empty() || !frames.is_empty();
        if !frames.is_empty() {
            let forward = stack::forward(&mut served.connection, INSTANCE, frames);
            served.answer(forward);
        }
        moved
    }

    /// What the stack sent the app since, waiting for some.
    fn take_relayed(&mut self, served: &mut Served) -> Vec<Vec<u8>> {
        let forwarded = stack::forwarded(&mut served.connection);
        let relayed: Vec<RelayedFrames> = served.answer(forwarded);
        relayed
            .into_iter()
            .inspect(|app| assert_eq!(app.instance, INSTANCE, "only one app is open"))
            .flat_map(|app| app.frames)
            .collect()
    }
}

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
        account: Account {
            local: true,
            server_url: String::new(),
            token: String::new(),
            account: *uuid::Uuid::from_u128(1).as_bytes(),
            organization: *uuid::Uuid::new_v4().as_bytes(),
            identity: [7; 32],
            display_name: "Guest".to_owned(),
            email: "guest@example.com".to_owned(),
        },
        apps: vec![StagedApp {
            name: "counter/manifest.json".to_owned(),
            manifest: COUNTER_APP.to_owned(),
            type_module_tag: Some([9; 32]),
        }],
        build: None,
        utc_offset: 0,
    };

    let mut served = Served::new(directory.clone());
    let started = stack::start(&mut served.connection, config);
    served.answer(started);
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
