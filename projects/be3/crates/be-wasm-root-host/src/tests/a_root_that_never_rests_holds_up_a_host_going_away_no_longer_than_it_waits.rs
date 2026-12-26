use super::{a_frame_begun_and_polled_is_drawn_without_its_host_ever_waiting::request, *};

/// Each step of the root wakes it for another, so nothing it is stepped for ever ends.
#[test]
fn a_root_that_never_rests_holds_up_a_host_going_away_no_longer_than_it_waits() {
    let mut root = root_unpaced().with_patience(PATIENT);
    root.begin_frame(request(SPINS), Instant::now() + PATIENT)
        .expect("the root runs");
    let started = Instant::now();
    root.leave(Duration::from_millis(100))
        .expect("the root runs on");
    assert!(started.elapsed() >= Duration::from_millis(100));
    assert!(started.elapsed() < PATIENT / 6, "the host goes on");
}
