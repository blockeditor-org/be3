use super::*;

#[test]
fn a_root_that_traps_says_so_to_a_host_that_goes_on() {
    let host = Host::start();
    host.show();
    host.ask(Duration::ZERO, Pace::Own(None));
    host.drawn();
    host.press(be_space_testing::TRAPS);
    let why = loop {
        match host.space.take() {
            Ok(_) => host
                .woken
                .recv_timeout(PATIENT)
                .expect("it says it stopped"),
            Err(why) => break why,
        }
    };
    assert!(why.contains("told to trap"), "it says why: {why}");
    assert!(!host.space.busy(), "nothing waits for it");
    // The host asks for a frame it will not get, and is not held up.
    host.ask(Duration::ZERO, Pace::Turns(Instant::now()));
    assert!(host.space.take().is_err());
}
