use super::*;

/// What another app asked of an app (a block to open) once it was asked for the root's frame: it
/// says it needs one for that, and is asked again in the frame under way (`frame_rounds`), so what
/// one press brings about in several apps is drawn once. One that needs a frame for anything else,
/// as for an edit the stack took in, or that says so before it began the frame asked for, is not.
#[test]
fn an_app_another_app_asks_something_of_is_drawn_again_in_the_same_frame() {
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
        let needs = |for_another_app| {
            let heard = Heard::FrameNeeded { for_another_app };
            app.state.borrow_mut().heard(heard);
        };

        ask();
        needs(true);
        assert!(!app.retold(), "the frame asked for shows it");
        present(true);
        assert!(!app.retold(), "an animation waits for the clock");

        needs(false);
        assert!(!app.retold(), "the next frame shows what it heard itself");
        needs(true);
        assert!(app.retold());

        ask();
        app.state.borrow_mut().run.pacing.laid_out();
        needs(true);
        assert!(app.retold(), "the frame laid out already lacks it");
    });
}
