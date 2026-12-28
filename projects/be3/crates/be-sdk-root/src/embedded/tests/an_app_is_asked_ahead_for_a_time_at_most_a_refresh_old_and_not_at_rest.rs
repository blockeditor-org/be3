use super::*;

/// What is asked ahead is drawn for the time of the root's last frame, so an app is asked only
/// while that is no older than a refresh. At rest it waits for the frame that what it says brings,
/// however often it says so, and starts what it animates at that frame's time.
#[test]
fn an_app_is_asked_ahead_for_a_time_at_most_a_refresh_old_and_not_at_rest() {
    let root = Root::new();
    let app = root.executor.enter(|| running("files", &[1]));
    app.state.borrow_mut().run.pacing = Pacing::default();

    needs_frame(&app);
    root.begins(&app, NOW);
    presents(&app, false);
    let first = asked_frames(&app);
    root.ends();
    root.waits(REFRESH);
    root.needs(&app);
    assert_eq!(asked_frames(&app), first + 1, "a refresh old");
    presents(&app, false);

    let began = NOW + REFRESH;
    needs_frame(&app);
    root.begins(&app, began);
    presents(&app, false);
    let resting = asked_frames(&app);
    root.ends();
    root.waits(REFRESH);
    for _ in 0..1_000 {
        root.waits(Duration::from_millis(10));
        root.needs(&app);
        assert_eq!(asked_frames(&app), resting);
    }

    let later = running_clock();
    assert!(later >= began + Duration::from_secs(10));
    root.begins(&app, later);
    assert_eq!(asked_frames(&app), resting + 1);
    presents(&app, true);
    let next = app.state.borrow().run.pacing.animation_frame(later);
    let after = be_sdk_app_host::pacing::just_after(later);
    assert_eq!(next, Some(after), "what it starts to animate starts then");
}
