use super::{a_frame_past_its_deadline_draws_without_the_child_it_waits_for::late, *};

#[test]
fn a_child_that_answers_after_its_frame_wakes_the_host() {
    let mut root = root_unpaced().with_patience(PATIENT);
    let (woken, wakes) = std::sync::mpsc::channel();
    root.on_wake(move || {
        // The test may have ended.
        let _ = woken.send(());
    });
    assert_eq!(shown(&late(&mut root, 1, Instant::now())), vec![ROOT_LAYER]);
    wakes
        .recv_timeout(PATIENT)
        .expect("the child's answer wakes the host, which sleeps between frames");
}
