use std::{
    cell::Cell,
    rc::Rc,
    task::{Context, Waker},
    time::Duration,
};

use crate::embedded::{frame_after, frame_awaited, set_clock, when_frame_awaited};

#[test]
fn a_task_that_starts_to_wait_between_frames_has_one_asked_for() {
    let asked = Rc::new(Cell::new(0));
    let heard = Rc::clone(&asked);
    when_frame_awaited(move || heard.set(heard.get() + 1));
    let frame = |at: u64| set_clock(Duration::from_secs(at), Duration::ZERO, 0);
    frame(1);
    let mut context = Context::from_waker(Waker::noop());
    let mut waiting = std::pin::pin!(frame_after(Duration::from_secs(5)));
    assert!(waiting.as_mut().poll(&mut context).is_pending());
    assert_eq!(asked.get(), 1);
    assert_eq!(frame_awaited(), Some(Duration::from_secs(1)));
    frame(2);
    assert!(waiting.as_mut().poll(&mut context).is_pending());
    assert_eq!(asked.get(), 2);
    assert_eq!(frame_awaited(), Some(Duration::from_secs(7)));
    frame(7);
    assert!(waiting.as_mut().poll(&mut context).is_ready());
    assert_eq!(asked.get(), 2);
    assert_eq!(frame_awaited(), None);
}
