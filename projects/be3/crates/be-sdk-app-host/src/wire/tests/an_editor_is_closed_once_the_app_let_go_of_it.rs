use std::{cell::RefCell, rc::Rc};

use be_sdk_api::ops::guest::{Executor, Serve, oneshot};

use super::*;

const INSTANCE: EditorInstanceId = EditorInstanceId(3);

/// An editor closes only as the app answers it, which it does with nothing more to say of it: the
/// grant that serves the editor is taken back then.
#[test]
fn an_editor_is_closed_once_the_app_let_go_of_it() {
    let (saved, saving) = oneshot::<()>();
    let saving = RefCell::new(Some(saving));
    let guest = Executor::new(Box::new(move |_, _| {
        let saving = saving.borrow_mut().take().expect("one editor opens");
        Serve::Resource {
            instance: Rc::new(()),
            on_drop: Box::new(|| {
                Box::pin(async {
                    saving.await;
                })
            }),
        }
    }));
    let mut wire = Wire::default();
    let mut heard = Vec::new();
    let exchange = |wire: &mut Wire, heard: &mut Vec<Heard>| {
        let mut sent = Vec::new();
        guest
            .step(wire.take_outbound(), &mut sent)
            .expect("the host's frames decode");
        for frame in sent {
            wire.receive(&frame, heard)
                .expect("the app's frames decode");
        }
    };
    wire.open(INSTANCE, "editor".to_owned(), true);
    exchange(&mut wire, &mut heard);
    wire.close(INSTANCE);
    exchange(&mut wire, &mut heard);
    assert!(heard.is_empty(), "the app has yet to close it: {heard:?}");

    saved.send(());
    exchange(&mut wire, &mut heard);
    assert!(matches!(heard[..], [Heard::Closed(INSTANCE)]), "{heard:?}");
}
