use super::*;

#[test]
fn with_the_clock_held_each_of_the_hosts_frames_waits_for_one_of_its() {
    let host = Host::start();
    host.show();
    host.press(be_space_testing::DRAWS_ON);
    let held = Instant::now();
    let mut last = None;
    // The first hears of the picture as it is drawn, so may show nothing yet.
    host.ask(Duration::ZERO, Pace::Turns(held));
    for frame in 1..10 {
        let time = Duration::from_millis(16) * frame;
        host.ask(time, Pace::Turns(held + time));
        let taken = host.space.take().expect("it draws");
        let shows = taken.drawn.expect("it drew in the host's frame").shows();
        assert_ne!(Some(&shows), last.as_ref(), "a frame of its own for each");
        assert_eq!(host.space.next(), Some(time), "which asks for the next");
        last = Some(shows);
    }
}
