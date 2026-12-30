use be_sdk_api::{
    app::embed::Editor,
    debug::debug,
    ops::{Connection, Incoming, Method, MethodId, OpError, OpId, Outcome, Side, guest::Executor},
    shell,
};

use super::*;

/// Passes frames until none moves: each call the app made of the method `named`, with the op it was
/// made under. What the app gives up, or what it was asked under ended, ends.
fn asked(app: &Executor, host: &mut Connection, named: MethodId) -> Vec<(OpId, Option<OpId>)> {
    let mut asked = Vec::new();
    loop {
        while let Some(event) = host.next_event() {
            match event {
                Incoming::Started(started) if started.method == named => {
                    asked.push((started.op, started.parent));
                }
                Incoming::Canceled { op } => host.complete(op, Outcome::Err(OpError::Canceled)),
                _ => {}
            }
        }
        let mut sent = Vec::new();
        app.step(host.take_outbound(), &mut sent)
            .expect("the host's frames decode");
        if sent.is_empty() {
            return asked;
        }
        for frame in sent {
            host.receive(&frame).expect("the app's frames decode");
        }
    }
}

fn method(methods: &[Method], named: &str) -> MethodId {
    let mut named = methods.iter().filter(|method| method.name.ends_with(named));
    named.next().expect("a method is named so").id
}

/// What serves an editor ended its hold and has yet to say what it opens as anew: what the editor
/// asks meanwhile, still open as before, is asked under the new hold, not refused under the old.
#[test]
fn an_editor_opening_anew_calls_under_the_hold_it_has_by_then() {
    let app = crate::wire::Shared::default().executor();
    let mut host = Connection::new(Side::Host);
    let opens = method(shell::METHODS, "#opening");
    Editor::new(&mut host, "grant".to_owned());
    let opened = asked(&app, &mut host, opens);
    let [(reads, Some(first))] = opened[..] else {
        panic!("it asks once what it opens as, under its hold: {opened:?}");
    };
    let Delivery::Open(opening) = opening() else {
        unreachable!("it is an opening");
    };
    host.complete(reads, Outcome::returned(&opening));
    asked(&app, &mut host, opens);

    host.complete(first, Outcome::Err(OpError::Canceled));
    let opened = asked(&app, &mut host, opens);
    let [(_, Some(anew))] = opened[..] else {
        panic!("it asks again, under a new hold: {opened:?}");
    };
    assert_ne!(anew, first);

    app.enter(|| {
        crate::asked::asking(Some(INSTANCE), || {
            debug::guest::performance("drawing".to_owned(), Vec::new()).detach();
        });
    });
    let made = asked(&app, &mut host, method(debug::METHODS, "#performance"));
    assert!(
        matches!(made[..], [(_, Some(under))] if under == anew),
        "{made:?}"
    );
}
