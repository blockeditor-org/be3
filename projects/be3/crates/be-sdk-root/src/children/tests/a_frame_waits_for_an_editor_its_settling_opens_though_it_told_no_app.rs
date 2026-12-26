use super::*;

/// What the apps placed has an editor opened that no app is told of: the frame waits for it and
/// settles again, so it shows in the frame that placed it. Nothing being opened, it settles once.
#[test]
fn a_frame_waits_for_an_editor_its_settling_opens_though_it_told_no_app() {
    let mut context = Context::from_waker(Waker::noop());
    let mut left = FRAME_ROUNDS;
    let settled = Cell::new(0);
    let opening = RefCell::new(None);
    let deadline = std::pin::pin!(std::future::pending::<()>());
    let settle = || {
        settled.set(settled.get() + 1);
        if settled.get() == 1 {
            *opening.borrow_mut() = Some(Opening::new());
        }
    };
    let mut frame = std::pin::pin!(frame_rounds(
        Vec::new,
        settle,
        Duration::ZERO,
        &mut left,
        deadline
    ));
    assert_eq!(frame.as_mut().poll(&mut context), Poll::Pending);
    assert_eq!(settled.get(), 1);
    opening.borrow_mut().take();
    assert_eq!(
        frame.as_mut().poll(&mut context),
        Poll::Ready(Answers::InTime)
    );
    assert_eq!(settled.get(), 2, "what opened is settled too");

    let mut left = FRAME_ROUNDS;
    let deadline = std::pin::pin!(std::future::pending::<()>());
    let settle = || settled.set(settled.get() + 1);
    let mut frame = std::pin::pin!(frame_rounds(
        Vec::new,
        settle,
        Duration::ZERO,
        &mut left,
        deadline
    ));
    assert_eq!(
        frame.as_mut().poll(&mut context),
        Poll::Ready(Answers::InTime)
    );
    assert_eq!(settled.get(), 3);
}
