use std::{
    cell::RefCell,
    future::Future,
    pin::Pin,
    rc::Rc,
    sync::{Arc, Mutex},
    task::{Context, Poll, Waker},
};

use super::*;
use crate::seen::{Handover, Worker, on_worker};

/// Pending once, then ready: a task's yield to the executor.
struct Yield(bool);

impl Future for Yield {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        match std::mem::replace(&mut self.0, true) {
            true => Poll::Ready(()),
            false => Poll::Pending,
        }
    }
}

type Task = Pin<Box<dyn Future<Output = ()>>>;

fn poll(task: &mut Task) -> bool {
    task.as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_ready()
}

#[test]
fn a_workers_mark_is_held_by_its_tasks_while_they_are_polled() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let child: Rc<RefCell<Option<Task>>> = Rc::default();
    let shared = Arc::new(Mutex::new(crate::worker::Shared::default()));
    let handover = Arc::new(Handover::default());
    let mut worker: Task = Box::pin(scoped({
        let (seen, child) = (Rc::clone(&seen), Rc::clone(&child));
        async move {
            let _worker = Worker::enter(&shared, &handover);
            seen.borrow_mut().push(("the worker", on_worker()));
            Yield(false).await;
            let spawned = Rc::clone(&seen);
            *child.borrow_mut() = Some(Box::pin(scoped(async move {
                spawned.borrow_mut().push(("a task the worker spawned", on_worker()));
            })));
            Yield(false).await;
        }
    }));
    assert!(!poll(&mut worker));
    seen.borrow_mut().push(("the reader between the worker's polls", on_worker()));
    let mut reader: Task = Box::pin(scoped({
        let seen = Rc::clone(&seen);
        async move { seen.borrow_mut().push(("a task the reader spawned", on_worker())) }
    }));
    assert!(poll(&mut reader));
    assert!(!poll(&mut worker));
    let mut spawned = child.borrow_mut().take().expect("the worker spawned a task");
    assert!(poll(&mut spawned));
    assert!(poll(&mut worker));
    assert_eq!(
        *seen.borrow(),
        [
            ("the worker", true),
            ("the reader between the worker's polls", false),
            ("a task the reader spawned", false),
            ("a task the worker spawned", true),
        ]
    );
}
