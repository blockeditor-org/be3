use super::*;

/// What an app heard elsewhere (the stack, another app) once it was asked for the root's frame:
/// it says it needs another, and is asked again in the frame under way (`frame_rounds`) and not in
/// the next, so what one press brings about in several apps is drawn once. An app that animates,
/// or that says so before it began the frame asked for, is not.
#[test]
fn an_app_that_needs_a_frame_after_its_last_is_drawn_again_in_the_same() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = running("files", &[1]);
        let present = |animating| {
            let mut state = app.state.borrow_mut();
            state.run.pacing.laid_out();
            state.run.pacing.presented(NOW, animating, None, false);
        };
        let ask = || {
            let mut state = app.state.borrow_mut();
            state.run.pacing = Pacing::default();
            state.run.pacing.need();
            asked(&mut state.run.pacing);
            state.retold = false;
        };
        let needs = || app.state.borrow_mut().heard(Heard::FrameNeeded);

        ask();
        needs();
        assert!(!app.retold(), "the frame asked for shows it");
        present(true);
        assert!(!app.retold(), "an animation waits for the clock");

        needs();
        assert!(app.retold());

        ask();
        app.state.borrow_mut().run.pacing.laid_out();
        needs();
        assert!(app.retold(), "the frame laid out already lacks it");
    });
}
