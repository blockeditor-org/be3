use std::{cell::Cell, rc::Rc};

use be_block_content::BlockContent as _;
use be_sdk_api::{blocks::guest::Replica, ops::guest::spawn};
use be_sdk_type_guest::editor::{FromEditor, ToEditor};
use be_type_example_counter::CounterContent;
use be_wasm_stack_api::{StagedApp, StartConfig, SyncState, stack::embed as stack};

use super::*;

/// What comes from the server has the stack's instance say so to who waits on it, though nobody
/// asks it anything: another device's edit reaches the editor open here, and that the account's
/// sign-in ended who waits on how saving goes.
#[test]
fn a_change_from_elsewhere_reaches_who_waits_on_the_stacks_instance() {
    let harness = crate::tests::Harness::start();
    harness.connect();
    let block = uuid::Uuid::new_v4();
    crate::tests::make(block, CounterContent::CONTENT_TYPE);
    crate::open(block, CounterContent::CONTENT_TYPE);
    crate::tests::add(block, 1);
    assert_eq!(crate::flush(), 0);

    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-elsewhere-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    // Its own core would stop a stack that is not of an account it keeps.
    std::fs::write(directory.join("fake-core"), "").expect("its core is the fake one");
    let net = Arc::new(be_lib_net::Native::default());
    let mut served = Served::reaching(directory.clone(), Some(net));
    let started = stack::start(
        &mut served.connection,
        StartConfig {
            dev_workspace: None,
            device: be_wasm_stack_api::DeviceClass::Desktop,
            desktop: false,
            device_name: "Desktop".to_owned(),
            background: false,
            apps: vec![StagedApp {
                id: "be3.counter".to_owned(),
                manifest: COUNTER_APP.to_owned(),
            }],
            build: Some(r#"{"id":"test"}"#.to_owned()),
        },
    );
    served.answer(started);
    let sign_in = format!(
        "sign-in {} {} {} {} {}",
        harness.organization,
        harness.url,
        harness.token,
        harness.account,
        harness.identity().map(|byte| byte.to_string()).join(","),
    );
    assert_eq!(served.report(&sign_in), "started");
    let saving = |served: &mut Served, seen: u64| {
        let saving = stack::saving(&mut served.connection, seen);
        served.answer(saving)
    };
    let mut last = saving(&mut served, 0);
    while last.sync != SyncState::Saved {
        last = saving(&mut served, last.generation);
    }

    let (_, mut app) = served.open(block);
    let (held, edits) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let heard = (Rc::clone(&held), Rc::clone(&edits));
    let _replica = app.under(|| {
        let replica = Rc::new(Replica::new(
            block.into_bytes(),
            CounterContent::CONTENT_TYPE.into_bytes(),
        ));
        let mut frames = replica.frames();
        let resend = replica.send(FromEditor::Resend.encode().into());
        spawn(async move {
            let _ = resend.await;
            while let Some(frame) = frames.recv().await {
                match ToEditor::decode(&frame.bytes) {
                    Some(ToEditor::Snapshot(_)) => heard.0.set(true),
                    Some(ToEditor::Operations(operations)) => {
                        heard.1.set(heard.1.get() + operations.len());
                    }
                    _ => {}
                }
            }
        });
        replica
    });
    served.until(&mut app, || held.get());
    let before = edits.get();
    crate::tests::add(block, 3);
    served.until(&mut app, || edits.get() > before);

    while last.sync != SyncState::Saved {
        last = saving(&mut served, last.generation);
    }
    crate::tests::runtime()
        .block_on(crate::accounts::logout(
            harness.url.clone(),
            harness.token.clone(),
            None,
        ))
        .expect("the server ends the sign-in");
    while matches!(last.sync, SyncState::Saved | SyncState::Syncing) {
        last = saving(&mut served, last.generation);
    }
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
