use std::{cell::Cell, rc::Rc, task::Poll};

use super::*;

/// A task that wakes itself while it is polled is queued again and polled once more in the
/// same settle, then left alone until something else wakes it.
#[test]
fn a_task_that_wakes_itself_as_it_is_polled_is_polled_once_more() {
    let executor = guest::Executor::new(Box::new(|_, _| {
        guest::Serve::Done(Outcome::Err(OpError::Unsupported))
    }));
    let polls = Rc::new(Cell::new(0u32));
    let polled = Rc::clone(&polls);
    executor.enter(|| {
        guest::spawn(std::future::poll_fn(move |context| {
            polled.set(polled.get() + 1);
            if polled.get() == 1 {
                context.waker().wake_by_ref();
                context.waker().wake_by_ref();
            }
            Poll::<()>::Pending
        }));
    });
    assert_eq!(polls.get(), 2, "polled once more for its own wakes");
    let mut outbound = Vec::new();
    executor.step(Vec::new(), &mut outbound).unwrap();
    assert_eq!(polls.get(), 2, "and not again unwoken");
}
