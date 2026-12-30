use be_sdk_app_host::{calls::Heard, wire::Wire};

use super::*;

/// The app learns which editor it holds only from what serves it, and answers its close though it
/// never did.
#[test]
fn an_editor_closed_before_it_heard_what_it_opens_as_is_let_go_of() {
    let wire = crate::wire::Shared::default();
    let executor = wire.executor();
    let mut host = Wire::default();
    let mut heard = Vec::new();
    let mut step = |host: &mut Wire| {
        let mut sent = Vec::new();
        executor
            .step(host.take_outbound(), &mut sent)
            .expect("the host's frames decode");
        for frame in sent {
            host.receive(&frame, &mut heard)
                .expect("the app's frames decode");
        }
    };
    host.open(INSTANCE, "grant".to_owned(), true);
    step(&mut host);
    host.close(INSTANCE);
    step(&mut host);
    step(&mut host);
    assert!(matches!(heard[..], [Heard::Closed(INSTANCE)]), "{heard:?}");
    assert!(wire.take_inbox().is_empty());
}
