use super::*;

/// A start shows the window's background, then its whole first screen, and nothing between them:
/// no menu of the root's, no bar before another, no pane without what is in it. One that takes
/// long shows one bar, and past its patience what there is.
#[test]
fn on_a_phone_a_start_shows_nothing_and_then_the_whole_screen() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.restart_on_a_phone("Pane \"Text\"");
    // The pictures it showed after the background alone.
    let seen = |host: &HostTest| {
        let blank = |picture: &&Vec<u8>| picture.iter().all(|grey| *grey == picture[0]);
        host.start_shown().iter().skip_while(blank).count()
    };
    let starts = |host: &mut HostTest, shown: &str| {
        host.start_recorded_on_a_phone(None);
        host.wait(shown);
        host.run(&["settle"]);
        assert_eq!(seen(host), 1, "the screens a start on {shown} shows");
        host.run(&["record", "stop"]);
        host.run(&["present", "now"]);
    };
    starts(&mut host, "Pane \"Text\"");

    // Its document never draws.
    host.start_recorded_on_a_phone(Some(("be3.text", "be3:app/host#laid_out")));
    // The stopped clock would wait for it.
    host.run(&["--no-settle", "clock", "run"]);
    host.run(&["--no-settle", "pause", "500"]);
    assert_eq!(seen(&host), 0, "the screens before a start takes long");
    host.run(&["--no-settle", "pause", "500"]);
    let screen = host.run(&["--no-settle", "tree"]);
    assert!(
        screen.contains("Loading the app") && !screen.contains("Pane"),
        "{screen}"
    );
    assert!(
        !screen.contains("Button"),
        "no menu beside the bar: {screen}"
    );
    assert!(seen(&host) > 0, "the bar shows");
    host.run(&["--no-settle", "pause", "1000"]);
    let screen = host.run(&["--no-settle", "tree"]);
    assert!(
        screen.contains("#dock.back") && !screen.contains("Loading the app"),
        "{screen}"
    );
    host.run(&["--no-settle", "close"]);
    host.wait("Button \"Close anyway\"");
    host.stops_after(&["--no-settle", "click", "Button \"Close anyway\""]);
}
