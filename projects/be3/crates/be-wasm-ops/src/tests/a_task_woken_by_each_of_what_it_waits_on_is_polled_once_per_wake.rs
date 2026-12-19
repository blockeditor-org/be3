use std::{cell::Cell, rc::Rc, task::Poll};

use super::*;

/// A task waiting on two things at once, each told of news in turn, is polled once for each:
/// its waker is the same at every poll, so each keeps it once, and a task woken again before
/// it is polled is queued once. With a new waker every poll and a wake queued every time, each
/// poll left one more waker with each, and each news woke it as often as it had been polled
/// since, so the polls a step made multiplied (a root frame spun for seconds after F6 moved the
/// keyboard between its apps).
#[test]
fn a_task_woken_by_each_of_what_it_waits_on_is_polled_once_per_wake() {
    let executor = guest::Executor::new(Box::new(|_, _| {
        guest::Serve::Done(Outcome::Err(OpError::Unsupported))
    }));
    let (left, right) = (Keeper::default(), Keeper::default());
    let polls = Rc::new(Cell::new(0u32));
    let (waits_left, waits_right, polled) = (left.clone(), right.clone(), Rc::clone(&polls));
    executor.enter(|| {
        guest::spawn(std::future::poll_fn(move |context| {
            polled.set(polled.get() + 1);
            waits_left.keep(context.waker());
            waits_right.keep(context.waker());
            Poll::<()>::Pending
        }));
    });
    assert_eq!(polls.get(), 1);
    for _ in 0..8 {
        executor.enter(|| left.news());
        executor.enter(|| right.news());
    }
    assert_eq!(polls.get(), 1 + 16, "one poll for each news");
    executor.enter(|| {
        left.news();
        right.news();
    });
    assert_eq!(
        polls.get(),
        1 + 16 + 1,
        "news of both before it is polled is one poll: it is queued once"
    );
    assert_eq!(
        (left.0.borrow().len(), right.0.borrow().len()),
        (1, 1),
        "each keeps the task's one waker"
    );
}
