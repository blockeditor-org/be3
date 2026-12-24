use super::*;

/// Whether a frame ends without its deadline, which never comes.
fn ends() -> bool {
    let mut context = Context::from_waker(Waker::noop());
    let deadline = std::pin::pin!(std::future::pending::<()>());
    let rounds = &mut { FRAME_ROUNDS };
    let frame = frame_rounds(Vec::new, || {}, Duration::ZERO, rounds, deadline);
    std::pin::pin!(frame).poll(&mut context).is_ready()
}

/// An editor that opens slowly has the frame it began in wait until its deadline; the frames after
/// go on without it, so what a person does elsewhere meanwhile keeps its pace, while they wait
/// for one that begins to open in them.
#[test]
fn a_slow_opening_holds_the_frame_it_began_in_and_none_after() {
    let slow = Opening::new();
    assert!(!ends(), "the frame it began in waits");
    let mut context = Context::from_waker(Waker::noop());
    let deadline = std::pin::pin!(std::future::ready(()));
    let rounds = &mut { FRAME_ROUNDS };
    let late = frame_rounds(Vec::new, || {}, Duration::ZERO, rounds, deadline);
    assert_eq!(
        std::pin::pin!(late).poll(&mut context),
        Poll::Ready(false),
        "a pass begun past its deadline has no time to draw again"
    );
    assert!(!ends(), "and waited for nothing, so the next frame does");
    let passed = Cell::new(false);
    let deadline = std::pin::pin!(std::future::poll_fn(|_| match passed.get() {
        true => Poll::Ready(()),
        false => Poll::Pending,
    }));
    let rounds = &mut { FRAME_ROUNDS };
    let frame = frame_rounds(Vec::new, || {}, Duration::ZERO, rounds, deadline);
    let mut frame = std::pin::pin!(frame);
    assert_eq!(frame.as_mut().poll(&mut context), Poll::Pending);
    passed.set(true);
    assert_eq!(frame.as_mut().poll(&mut context), Poll::Ready(false));
    assert!(ends() && ends(), "none after its deadline does");

    let next = Opening::new();
    assert!(!ends(), "one that begins later is waited for");
    drop(slow);
    assert!(!ends(), "the slow one's end is not the other's");
    drop(next);
    assert!(ends());
}
