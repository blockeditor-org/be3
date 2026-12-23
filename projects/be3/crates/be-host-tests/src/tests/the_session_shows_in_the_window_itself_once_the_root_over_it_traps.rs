use super::*;

/// be-space's root trapping takes neither be-root nor the host with it: be-root's window fills
/// the host's again, and hears it.
#[test]
fn the_session_shows_in_the_window_itself_once_the_root_over_it_traps() {
    let mut host = HostTest::start(Options {
        gpu: true,
        space: Some(be_space_testing::ENTRY),
        ..Options::default()
    });
    let [first, _] = colors_of_halves(&mut host);
    assert_eq!(first, 1, "the root over it shows an emptied picture there");
    host.key("F2");
    host.run(&["settle"]);
    let [first, last] = colors_of_halves(&mut host);
    assert!(
        first > 10 && last > 10,
        "both halves of the window show the session: {first} and {last} colors"
    );
    host.click("Tab \"History\"");
    host.wait("Tab \"History\" selected");
    host.close();
}
