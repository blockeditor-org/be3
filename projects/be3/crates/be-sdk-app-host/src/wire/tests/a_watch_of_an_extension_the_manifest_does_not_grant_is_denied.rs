use std::{cell::RefCell, rc::Rc};

use be_sdk_api::PowerAction;
use be_sdk_api::PowerWatch;
use be_sdk_api::RoleWatch;
use be_sdk_api::Watched;
use be_sdk_api::desktop::power::guest as power;
use be_sdk_api::ops::OpError;
use be_sdk_api::ops::guest::Executor;
use be_sdk_api::ops::guest::Serve;
use be_sdk_api::ops::guest::spawn;
use be_sdk_api::ops::guest::with_parent;

use super::*;

const INSTANCE: EditorInstanceId = EditorInstanceId(3);

fn open() -> Opening {
    Opening {
        instance: INSTANCE,
        editor: [1; 16],
        account_id: [4; 16],
        organization_id: [5; 16],
        client_id: [6; 16],
        offers_share: true,
        context: be_sdk_api::EditorContext {
            editable: true,
            ..Default::default()
        },
        kind: be_sdk_api::OpeningKind::Block(be_sdk_api::OpenBlock {
            block_id: [2; 16],
            block_type: [3; 16],
            view_block: None,
            page_origin: String::new(),
            host_palette: false,
        }),
    }
}

pub(super) fn exchange(wire: &mut Wire, guest: &Executor, heard: &mut Vec<Heard>) {
    loop {
        let mut items = Vec::new();
        guest
            .step(wire.take_outbound(), &mut items)
            .expect("the host's frames decode");
        if items.is_empty() {
            return;
        }
        for item in items {
            wire.receive(&item, heard)
                .expect("the guest's frames decode");
        }
    }
}

type Answer = Rc<RefCell<Option<Result<(), OpError>>>>;

fn watched<W: Watched>(guest: &Executor, editor: OpId) -> Answer {
    let answer = Answer::default();
    let told = Rc::clone(&answer);
    guest.enter(|| {
        let watch = with_parent(editor, W::open);
        spawn(async move {
            *told.borrow_mut() = Some(watch.next().await.map(drop));
        });
    });
    answer
}

pub(super) fn opened(wire: &mut Wire) -> (Executor, OpId, Vec<Heard>) {
    let editor = Rc::new(std::cell::Cell::new(None));
    let served = Rc::clone(&editor);
    let guest = Executor::new(Box::new(move |_, started| {
        served.set(Some(started.op));
        Serve::Resource {
            instance: Rc::new(()),
            on_drop: Box::new(|| Box::pin(async {})),
        }
    }));
    let mut heard = Vec::new();
    wire.open(open());
    exchange(wire, &guest, &mut heard);
    let editor = editor.get().expect("the guest served the editor");
    (guest, editor, heard)
}

#[test]
fn a_watch_of_an_extension_the_manifest_does_not_grant_is_denied() {
    let mut wire = Wire::default();
    let (guest, editor, mut heard) = opened(&mut wire);
    let power = watched::<PowerWatch>(&guest, editor);
    let administrator = watched::<RoleWatch>(&guest, editor);
    guest.enter(|| with_parent(editor, || power::request(PowerAction::PowerOff)).detach());
    exchange(&mut wire, &guest, &mut heard);
    assert!(
        matches!(*power.borrow(), Some(Err(_))),
        "an app that names no extension may not watch one"
    );
    assert!(
        matches!(heard.as_slice(), [Heard::Watch(INSTANCE, open, _)] if *open == RoleWatch::OPEN),
        "the account's watches are core, and the call is dropped: {heard:?}"
    );
    assert_eq!(*administrator.borrow(), None, "it waits for the value");

    let mut wire = Wire::granting(vec!["be3:desktop".to_owned()]).offering(|_| true);
    let (guest, editor, mut heard) = opened(&mut wire);
    let power = watched::<PowerWatch>(&guest, editor);
    guest.enter(|| with_parent(editor, || power::request(PowerAction::PowerOff)).detach());
    exchange(&mut wire, &guest, &mut heard);
    assert_eq!(*power.borrow(), None, "a granted watch waits for the value");
    assert!(matches!(
        heard.as_slice(),
        [Heard::Watch(INSTANCE, open, _), Heard::Published(INSTANCE, _)]
            if *open == PowerWatch::OPEN
    ));

    let mut wire = Wire::granting(vec!["be3:desktop".to_owned()]);
    let (guest, editor, mut heard) = opened(&mut wire);
    let power = watched::<PowerWatch>(&guest, editor);
    exchange(&mut wire, &guest, &mut heard);
    assert!(
        matches!(*power.borrow(), Some(Err(_))),
        "a host that does not offer an extension's interface refuses it even where it is granted"
    );
}
