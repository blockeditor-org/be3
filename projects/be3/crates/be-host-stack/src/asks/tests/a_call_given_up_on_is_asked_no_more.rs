use std::{cell::Cell, rc::Rc};

use futures_util::FutureExt as _;

use super::*;

/// A call that names what never comes waits for as long as its caller does, and goes with it: one
/// kept would be asked again each step until the app that named it closes.
#[test]
fn a_call_given_up_on_is_asked_no_more() {
    let asks = Asks::default();
    let asked = Rc::new(Cell::new(0));
    let counted = Rc::clone(&asked);
    let never = asks.ask(move || {
        counted.set(counted.get() + 1);
        None::<()>
    });
    let known = Rc::new(Cell::new(None));
    let knows = Rc::clone(&known);
    let waits = asks.ask(move || knows.get());
    asks.step();
    assert_eq!(asked.get(), 2, "it is asked again while its caller waits");

    drop(never);
    known.set(Some("listed"));
    asks.step();
    assert_eq!(
        waits.now_or_never(),
        Some(Some("listed")),
        "another is answered"
    );
    asks.step();
    assert_eq!(asked.get(), 2);
}
