use super::*;

/// The host locks the session as its root asks, so of the frame the root asked in, which is not
/// of its lock screen, the window shows nothing.
#[test]
fn a_window_never_shows_the_frame_in_which_its_root_locks_the_session() {
    let mut host = HostTest::root(
        be_wasm_root_testing::ENTRY,
        Options {
            gpu: true,
            ..Options::default()
        },
    );
    host.start_screen_lock();
    host.run(&["settle"]);
    let before = host.shot();
    host.key("F9");
    assert!(
        host.shot() == before,
        "the window shows what it did before its root locked the session"
    );
    host.close();
}
