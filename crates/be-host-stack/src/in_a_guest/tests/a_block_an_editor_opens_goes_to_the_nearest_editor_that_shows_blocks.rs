use std::{cell::Cell, cell::RefCell, rc::Rc};

use be_sdk_api::blocks::guest::{ShowRequests, open_block};
use be_sdk_api::blocks::{OpenRequest, ShowRequest};
use be_sdk_api::ops::guest::{Executor, Serve, spawn, with_parent};
use be_sdk_app_host::wire::Wire;
use be_wasm_stack_api::stack::embed as stack;
use be_wasm_stack_api::{Shown, ShownBlock, StagedApp, StartConfig};

use super::*;

/// A block an editor the stack's instance opened asks to open (`blocks.open-block`) goes to the
/// nearest of it and the editors placing it whose manifest accepts show requests, as be-host
/// routes what a root's editors open: a counter that accepts them is asked to show it itself.
#[test]
fn a_block_an_editor_opens_goes_to_the_nearest_editor_that_shows_blocks() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-raised-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    // The counter's editor, accepting show requests.
    let manifest = COUNTER_APP.replacen(
        r#""views":["Main"]"#,
        r#""views":["Main"],"accepts":["show_block"]"#,
        1,
    );
    assert_ne!(
        manifest, COUNTER_APP,
        "the counter's editor accepts show requests"
    );
    let config = StartConfig {
        dev_workspace: Some(be_wasm_stack_api::DevWorkspace::default()),
        device: be_wasm_stack_api::DeviceClass::Desktop,
        desktop: false,
        device_name: "Desktop".to_owned(),
        apps: vec![StagedApp {
            name: "counter/manifest.json".to_owned(),
            manifest,
            type_module_tag: Some([9; 32]),
        }],
        build: None,
        utc_offset: 0,
    };
    let mut served = Served::new(directory.clone());
    start_and_open(&mut served, config);
    let block = uuid::Uuid::new_v4();
    assert_eq!(served.report(&format!("count {block} 0 0")), "counted 0");

    let shown = Shown::Block(ShownBlock {
        block: block.into_bytes(),
        editor: None,
        view_block: None,
    });
    let opening = stack::open_editor(&mut served.connection, INSTANCE, shown);
    let opened = served.answer(opening).expect("the editor opens");
    let editor = Rc::new(Cell::new(None));
    let started = Rc::clone(&editor);
    let mut root = Root {
        wire: Wire::default(),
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

    // The editor hears what it is asked to show, and asks to open another block.
    let other = uuid::Uuid::new_v4();
    let shows = Rc::new(RefCell::new(Vec::new()));
    let into = Rc::clone(&shows);
    root.app.enter(|| {
        with_parent(editor, || {
            let requests = ShowRequests::new();
            spawn(async move {
                while let Ok(asked) = requests.next().await {
                    into.borrow_mut().extend(asked);
                }
            });
            open_block(OpenRequest {
                block_id: other.into_bytes(),
                block_type: [3; 16],
                via: None,
                editor: None,
                at: None,
            })
            .detach();
        });
    });
    let shown = || {
        shows.borrow().iter().any(|request| {
            matches!(request, ShowRequest::Block(open) if open.block_id == other.into_bytes())
        })
    };
    while root.exchange(&mut served, Vec::new()) {}
    while !shown() {
        let relayed = root.take_relayed(&mut served);
        root.exchange(&mut served, relayed);
        while root.exchange(&mut served, Vec::new()) {}
    }
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
