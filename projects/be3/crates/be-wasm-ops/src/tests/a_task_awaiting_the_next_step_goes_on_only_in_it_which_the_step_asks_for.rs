use std::{cell::Cell, rc::Rc};

use super::*;

/// A task that awaits the next step (`next_step`) goes on in the step its host begins next,
/// which the step it waited in asks for as it ends, not in a step again within the same one
/// (`step_again`), however many times it is woken meanwhile.
#[test]
fn a_task_awaiting_the_next_step_goes_on_only_in_it_which_the_step_asks_for() {
    let executor = guest::Executor::new(Box::new(|_, _| {
        guest::Serve::Done(Outcome::Err(OpError::Unsupported))
    }));
    let asked = Rc::new(Cell::new(0u32));
    let asking = Rc::clone(&asked);
    executor.set_waker(move || asking.set(asking.get() + 1));
    let pieces = Rc::new(Cell::new(0u32));
    let done = Rc::clone(&pieces);
    let mut outbound = Vec::new();
    executor.step(Vec::new(), &mut outbound).unwrap();
    executor.enter(|| {
        guest::spawn(async move {
            for _ in 0..3 {
                done.set(done.get() + 1);
                guest::next_step().await;
            }
        });
    });
    assert_eq!(pieces.get(), 1, "the first piece runs as the task starts");
    executor.step_again(Vec::new(), &mut outbound).unwrap();
    assert_eq!(
        pieces.get(),
        1,
        "a step again within the step is not the next"
    );
    let before = asked.get();
    executor.step(Vec::new(), &mut outbound).unwrap();
    assert_eq!(pieces.get(), 2, "the next step runs the next piece");
    assert!(
        asked.get() > before,
        "and asks for the one after as it ends"
    );
    executor.step(Vec::new(), &mut outbound).unwrap();
    executor.step(Vec::new(), &mut outbound).unwrap();
    assert_eq!(pieces.get(), 3);
    let before = asked.get();
    executor.step(Vec::new(), &mut outbound).unwrap();
    assert_eq!(asked.get(), before, "a task done waits for no step");
}
