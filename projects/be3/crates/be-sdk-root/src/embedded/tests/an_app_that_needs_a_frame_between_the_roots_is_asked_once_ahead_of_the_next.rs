use super::*;

/// What an app hears between two frames of the root's, or too late in one, it draws while the next
/// waits for the display, in one step with all else it hears until then. One that animates draws
/// for the time the frame shows.
#[test]
fn an_app_that_needs_a_frame_between_the_roots_is_asked_once_ahead_of_the_next() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    let step = || {
        executor
            .step(Vec::new(), &mut Vec::new())
            .expect("nothing arrives");
    };
    let app = executor.enter(|| running("files", &[1]));
    let needs = || {
        let heard = Heard::FrameNeeded {
            for_another_app: false,
        };
        executor.enter(|| app.state.borrow_mut().heard(heard));
        step();
        step();
    };
    let presents = |animating| {
        let mut state = app.state.borrow_mut();
        state.run.pacing.laid_out();
        state.run.pacing.presented(NOW, animating, None, false);
    };
    // The root's next frame begins, and asks for none itself.
    let begins = || {
        set_clock(NOW, NOW, 0);
        app.state.borrow_mut().ahead = false;
    };
    app.state.borrow_mut().run.pacing = Pacing::default();

    begins();
    needs();
    assert_eq!(asked_frames(&app), 0, "the root's frame asks for it itself");
    executor.enter(frame_over);
    assert_eq!(asked_frames(&app), 1);
    presents(false);
    needs();
    assert_eq!(asked_frames(&app), 1, "once");

    begins();
    executor.enter(frame_over);
    assert_eq!(asked_frames(&app), 2, "what is left is drawn next");
    presents(false);
    begins();
    executor.enter(frame_over);
    assert_eq!(asked_frames(&app), 2, "nothing is asked of one at rest");
    needs();
    assert_eq!(asked_frames(&app), 3, "as soon as it says so");
    presents(true);

    begins();
    executor.enter(frame_over);
    needs();
    assert_eq!(asked_frames(&app), 3, "an animation waits for the clock");
}
