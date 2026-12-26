use super::*;

/// Apps that answer each other for ever hold a frame no longer for its being drawn again: what it
/// draws goes on in the rounds it has left, and in none past them.
#[test]
fn a_frame_drawn_again_asks_its_apps_in_the_rounds_it_has_left() {
    let mut context = Context::from_waker(Waker::noop());
    let opening = RefCell::new(None);
    let settled = Cell::new(0);
    let mut left = FRAME_ROUNDS;
    // Each settling opens another editor, `opens` times, and each round waits for the last.
    let mut draw = |left: &mut usize, opens: usize| {
        let until = settled.get() + opens;
        let settle = || {
            settled.set(settled.get() + 1);
            if settled.get() < until {
                *opening.borrow_mut() = Some(Opening::new());
            }
        };
        let deadline = std::pin::pin!(std::future::pending::<()>());
        let frame = frame_rounds(Vec::new, settle, Duration::ZERO, left, deadline);
        let mut frame = std::pin::pin!(frame);
        loop {
            if let Poll::Ready(answers) = frame.as_mut().poll(&mut context) {
                break answers == Answers::InTime;
            }
            opening.borrow_mut().take();
        }
    };
    assert!(draw(&mut left, 2));
    assert_eq!((settled.get(), left), (2, FRAME_ROUNDS - 2));
    *opening.borrow_mut() = Some(Opening::new());
    assert!(draw(&mut left, usize::MAX / 2));
    assert_eq!((settled.get(), left), (FRAME_ROUNDS, 0));
    assert!(draw(&mut left, 1));
    assert_eq!(settled.get(), FRAME_ROUNDS, "no round is left");
    opening.borrow_mut().take();
}
