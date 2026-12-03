use std::{cell::Cell, rc::Rc, task::Poll};

use super::*;

/// An export that spawns a task while it is first polled, then waits on something that wakes it
/// later, is woken itself and answers: it is polled first as the task it becomes, and the task it
/// spawned takes another number, so the waker it left then wakes it, not the task it spawned.
#[test]
fn an_export_that_spawns_a_task_as_it_starts_is_still_woken_itself() {
    let keeper = Keeper::default();
    let ready = Rc::new(Cell::new(false));
    let (waits, answers) = (keeper.clone(), Rc::clone(&ready));
    let executor = guest::Executor::new(Box::new(move |_, _| {
        let (waits, answers) = (waits.clone(), Rc::clone(&answers));
        guest::Serve::Later(Box::pin(async move {
            guest::spawn(async {});
            // Its waker is kept once, from its first poll, as a call kept until it is answered
            // keeps the waker it was first polled with.
            let kept = Cell::new(false);
            std::future::poll_fn(move |context| match answers.get() {
                true => Poll::Ready(Outcome::returned_as::<wire::Plain, _>(&7u32)),
                false => {
                    if !kept.replace(true) {
                        waits.keep(context.waker());
                    }
                    Poll::Pending
                }
            })
            .await
        }))
    }));
    let mut host = Connection::new(Side::Host);
    let asked = host.start(None, method_id("test#count"), encode(&()));
    let mut outbound = Vec::new();
    executor.step(host.take_outbound(), &mut outbound).unwrap();
    for frame in outbound.drain(..) {
        host.receive(&frame).unwrap();
    }
    assert!(events(&mut host).is_empty(), "it waits");

    ready.set(true);
    executor.enter(|| keeper.news());
    executor.step(Vec::new(), &mut outbound).unwrap();
    for frame in outbound {
        host.receive(&frame).unwrap();
    }
    assert_eq!(
        events(&mut host),
        vec![Incoming::Completed {
            op: asked,
            outcome: Outcome::returned_as::<wire::Plain, _>(&7u32),
        }]
    );
}
