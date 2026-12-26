use super::*;

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    task::Wake,
};

struct Woken(AtomicBool);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// A frame waits for an editor that opens in a running app, its grant and the stack's answer, and
/// goes on as soon as it is open. On a slow one it goes out at its deadline without it, and the
/// next waits for it again, no longer than its own.
#[test]
fn an_opening_not_answered_by_the_deadline_holds_up_no_frame() {
    let woken = Arc::new(Woken(AtomicBool::new(false)));
    let waker = Waker::from(Arc::clone(&woken));
    let mut context = Context::from_waker(&waker);
    let opening = Opening::new();

    for _ in 0..2 {
        let passed = Cell::new(false);
        let mut deadline = std::pin::pin!(std::future::poll_fn(|_| match passed.get() {
            true => Poll::Ready(()),
            false => Poll::Pending,
        }));
        let mut frame = std::pin::pin!(frames(Vec::new(), Duration::ZERO, deadline.as_mut()));
        assert_eq!(frame.as_mut().poll(&mut context), Poll::Pending);
        passed.set(true);
        assert_eq!(
            frame.as_mut().poll(&mut context),
            Poll::Ready(Answers::Late { picture: false }),
            "it goes out without the editor"
        );
    }

    let mut deadline = std::pin::pin!(std::future::pending::<()>());
    let mut frame = std::pin::pin!(frames(Vec::new(), Duration::ZERO, deadline.as_mut()));
    assert_eq!(frame.as_mut().poll(&mut context), Poll::Pending);
    assert!(!woken.0.load(Ordering::Relaxed));
    drop(opening);
    assert!(woken.0.load(Ordering::Relaxed), "the frame hears of it");
    assert_eq!(
        frame.as_mut().poll(&mut context),
        Poll::Ready(Answers::InTime)
    );
}
