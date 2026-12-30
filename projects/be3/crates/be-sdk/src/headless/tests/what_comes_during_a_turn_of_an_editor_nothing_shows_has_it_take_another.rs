use std::cell::Cell;
use std::rc::Rc;

use be_sdk_api::{
    EditorContext, EditorInstanceId, HelloAccepted, OpenHost, Opening, OpeningKind, Surroundings,
};
use uuid::Uuid;

use crate::headless::HeadlessApp;
use crate::host::Host;
use crate::toolkit::Toolkit;

const INSTANCE: EditorInstanceId = EditorInstanceId(1);

/// No frame takes its mark, so the turn does: before it, or news that comes during it waits for
/// whatever wakes the editor next.
#[test]
fn what_comes_during_a_turn_of_an_editor_nothing_shows_has_it_take_another() {
    let mut app = HeadlessApp::new("unseen", "Unseen", "1");
    app.accept(HelloAccepted {
        host_name: "test host".into(),
        surface: None,
        surroundings: Surroundings::default(),
    })
    .unwrap();
    let turns = Rc::new(Cell::new(0));
    let taken = Rc::clone(&turns);
    let open = move |opening: crate::Opening| -> Box<dyn std::any::Any> {
        let toolkit = Toolkit::of(opening.editor());
        let waker = toolkit.waker();
        toolkit.on_turn(move || {
            taken.set(taken.get() + 1);
            if taken.get() == 1 {
                waker.wake();
            }
        });
        Box::new(())
    };
    let views = Box::new(|_: &crate::Module| panic!("nothing shows it"));
    app.adopt(INSTANCE, Host::default(), Box::new(open), views);
    app.open(Opening {
        instance: INSTANCE,
        editor: Uuid::from_u128(1),
        account_id: Uuid::from_u128(2),
        organization_id: Uuid::from_u128(3),
        client_id: Uuid::from_u128(4),
        settings: Vec::new(),
        offers_share: true,
        context: EditorContext::default(),
        kind: OpeningKind::Host(OpenHost {
            block_id: Uuid::from_u128(5),
            block_type: Uuid::from_u128(6),
        }),
    })
    .unwrap();
    app.outbound();
    assert_eq!(turns.get(), 1);
    app.outbound();
    assert_eq!(turns.get(), 2, "it was woken during its turn");
    app.outbound();
    assert_eq!(turns.get(), 2, "nothing woke it");
}
