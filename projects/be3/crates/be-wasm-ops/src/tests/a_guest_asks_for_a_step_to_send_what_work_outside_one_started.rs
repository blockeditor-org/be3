use std::{cell::Cell, rc::Rc};

use super::*;

/// Work a guest does outside a step (`enter`) that starts a call asks for a step, which sends
/// the call; work that sends nothing asks for none.
#[test]
fn a_guest_asks_for_a_step_to_send_what_work_outside_one_started() {
    let executor = guest::Executor::new(Box::new(|_, _| {
        guest::Serve::Done(Outcome::Err(OpError::Unsupported))
    }));
    let woken = Rc::new(Cell::new(0));
    let wakes = Rc::clone(&woken);
    executor.set_waker(move || wakes.set(wakes.get() + 1));

    executor.enter(|| guest::spawn(async {}));
    assert_eq!(woken.get(), 0, "work that sent nothing asks for no step");

    executor.enter(|| {
        guest::spawn(async {
            let _ = guest::call::<u32, wire::Plain, _>(method_id("test#ask"), &()).await;
        });
    });
    assert_eq!(woken.get(), 1, "a call started outside a step asks for one");
    let mut outbound = Vec::new();
    executor.step(Vec::new(), &mut outbound).unwrap();
    let mut host = Connection::new(Side::Host);
    for frame in outbound {
        host.receive(&frame).unwrap();
    }
    assert!(
        matches!(events(&mut host).as_slice(), [Incoming::Started(asked)] if asked.method == method_id("test#ask")),
        "and that step sends it"
    );
}
