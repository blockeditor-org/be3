use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    task::{Poll, Waker},
};

use super::*;

/// What a task waits for until it is `say`d.
#[derive(Clone, Default)]
struct Said(Rc<(Cell<bool>, RefCell<Option<Waker>>)>);

impl Said {
    fn say(&self) {
        self.0.0.set(true);
        self.0.1.take().expect("a task waits").wake();
    }

    fn wait(&self) -> impl Future<Output = ()> + 'static {
        let said = self.clone();
        std::future::poll_fn(move |context| match said.0.0.get() {
            true => Poll::Ready(()),
            false => {
                said.0.1.replace(Some(context.waker().clone()));
                Poll::Pending
            }
        })
    }
}

/// A guest looks at what changed after a step (`take_called`) that ran a task of its own, but not
/// after one that ran only what goes on beside it (`spawn_beside`), with what that spawned, or
/// what waits to answer (`waiting`).
#[test]
fn a_guest_looks_at_what_a_step_did_only_where_more_than_a_wait_ran() {
    let executor = guest::Executor::new(Box::new(|_, _| {
        guest::Serve::Done(Outcome::Err(OpError::Unsupported))
    }));
    let step = || executor.step(Vec::new(), &mut Vec::new()).unwrap();
    step();
    assert!(!executor.take_called(), "nothing ran");

    let said = Said::default();
    executor.enter(|| guest::spawn(said.wait()));
    assert!(executor.take_called(), "a task of its own started");
    assert!(!executor.take_called(), "which is told of once");
    said.say();
    step();
    assert!(executor.take_called(), "and went on");

    let said = Said::default();
    let waited = said.wait();
    executor.enter(|| guest::spawn_beside(async move { guest::spawn(waited) }));
    assert!(!executor.take_called(), "what runs beside it started");
    said.say();
    step();
    assert!(!executor.take_called(), "and what that spawned went on");

    let said = Said::default();
    executor.enter(|| guest::spawn(guest::waiting(said.wait())));
    said.say();
    step();
    assert!(!executor.take_called(), "a wait was answered");
}
