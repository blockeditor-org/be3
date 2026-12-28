use super::{a_frame_past_its_deadline_draws_without_the_child_it_waits_for::late, *};

/// While the host's next frame waits for the display, what a child sends steps the root all the
/// same, once it is there: nothing of it is left for the frame.
#[test]
fn a_root_takes_in_between_frames_what_its_child_answers() {
    let mut root = root_unpaced().with_patience(PATIENT);
    let (woken, wakes) = std::sync::mpsc::channel();
    root.on_wake(move || {
        // The test may have ended.
        let _ = woken.send(());
    });
    assert_eq!(shown(&late(&mut root, 1, Instant::now())), vec![ROOT_LAYER]);
    while root.core.apps_unsettled().is_some() {
        wakes
            .recv_timeout(PATIENT)
            .expect("the child's answer wakes the host");
        root.go_on(Instant::now() + PATIENT)
            .expect("the root takes it in");
    }
    assert!(!root.core.owes_step());
}
