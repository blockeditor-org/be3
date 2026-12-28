use super::*;

/// What an app hears between two frames of the root's, or too late in one, it draws while the next
/// waits for the display, in one step with all else it hears until then. One that animates draws
/// for the time the frame shows, and at rest so does every app, as the clock last told is old.
#[test]
fn an_app_that_needs_a_frame_between_the_roots_is_asked_once_ahead_of_the_next() {
    let root = Root::new();
    let app = root.executor.enter(|| running("files", &[1]));
    app.state.borrow_mut().run.pacing = Pacing::default();
    let refresh = |number| NOW + Duration::from_millis(16) * number;

    root.begins(&app, refresh(0));
    root.needs(&app);
    assert_eq!(asked_frames(&app), 0, "the root's frame asks for it itself");
    root.ends(true);
    assert_eq!(asked_frames(&app), 1);
    presents(&app, false);
    root.needs(&app);
    assert_eq!(asked_frames(&app), 1, "once");

    root.begins(&app, refresh(1));
    assert_eq!(asked_frames(&app), 2, "what is left is drawn next");
    presents(&app, false);
    root.ends(true);
    assert_eq!(
        asked_frames(&app),
        2,
        "nothing is asked of one that needs none"
    );
    root.needs(&app);
    assert_eq!(asked_frames(&app), 3, "as soon as it says so");
    presents(&app, false);

    root.begins(&app, refresh(2));
    root.ends(false);
    root.needs(&app);
    assert_eq!(
        asked_frames(&app),
        3,
        "at rest it waits for the frame that brings"
    );
    let later = refresh(2) + Duration::from_secs(10);
    root.begins(&app, later);
    assert_eq!(asked_frames(&app), 4);
    presents(&app, true);
    let next = app.state.borrow().run.pacing.animation_frame(later);
    let after = be_sdk_app_host::pacing::just_after(later);
    assert_eq!(next, Some(after), "what it starts to animate starts then");
    root.ends(true);
    root.needs(&app);
    assert_eq!(asked_frames(&app), 4, "an animation waits for the clock");
}
