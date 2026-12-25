use super::*;

/// The host asks once and is then held up for good, as by a frame of the compositor's that never
/// ends: what it shows moves on all the same, each frame no sooner than a refresh after the last.
#[test]
fn a_root_whose_host_never_comes_back_draws_on_at_its_own_pace() {
    let refresh = Duration::from_millis(5);
    let host = Host::start();
    host.show();
    host.press(be_space_testing::DRAWS_ON);
    host.ask(Duration::ZERO, Pace::Own(Some(refresh)));
    let first = host.drawn();
    let began = Instant::now();
    let mut last = first.shows();
    const FRAMES: u32 = 20;
    for _ in 0..FRAMES {
        let shows = host.drawn().shows();
        assert_ne!(shows, last, "each frame shows another present");
        last = shows;
    }
    assert!(
        began.elapsed() >= refresh * (FRAMES - 2),
        "it draws at most once a refresh"
    );
}
