use super::*;

/// With the clock running, as a person's does, the compositor's frames are stepped without
/// waiting on its apps, and one that asks for the lock is shown to the root over it no more than
/// a window shows it: the pictures from before the lock are gone, and none comes until the
/// compositor draws its lock screen, which this one never does.
#[test]
fn a_root_that_locks_its_session_leaves_nothing_of_it_to_a_root_in_space() {
    let mut host = HostTest::root(
        be_wasm_root_testing::ENTRY,
        Options {
            gpu: true,
            space: Some(be_space_testing::ENTRY),
            ..Options::default()
        },
    );
    host.start_screen_lock();
    host.key("F8");
    host.run(&["settle"]);
    let shown = colors_of_halves(&mut host)[1];
    assert!(
        shown > 1,
        "it shows the compositor's window: {shown} colors"
    );
    host.run(&["clock", "run"]);
    host.run(&["--no-settle", "key", "F9"]);
    assert_eq!(
        colors_of_halves(&mut host),
        [1, 1],
        "it has nothing of the session to show once its compositor locks it"
    );
    // It draws at every frame while the clock runs, so nothing settles.
    host.run(&["--no-settle", "clock", "stop"]);
    host.close();
}
