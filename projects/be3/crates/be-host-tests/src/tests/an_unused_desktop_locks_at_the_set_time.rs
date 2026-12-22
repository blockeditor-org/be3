use super::*;

const MINUTE: u32 = 60_000;

/// The root locks a session nobody uses at the time its settings set, counted from its last
/// use however far apart the frames are: input starts the count again, and a program that holds the
/// session awake holds it off, and a time of its own set for the lock is the one it goes by.
#[test]
fn an_unused_desktop_locks_at_the_set_time() {
    let mut host = HostTest::start(Options {
        desktop: true,
        // The compositor the window opens in runs on a device.
        gpu: true,
        ..Options::default()
    });
    const LOCKED: &str = "TextInput \"Password\"";
    host.open_test_window("Film");
    host.wait("Button \"Be tool wayland window — Film\"");
    host.click("#workspace.window");
    host.wait("Button \"Pressed — Film\"");
    host.run(&["settle"]);

    // The defaults: the screens go off after ten minutes, and it locks with them.
    host.pause(9 * MINUTE);
    host.key("a");
    host.wait("Button \"Typed — Film\"");
    host.pause(9 * MINUTE);
    assert!(!host.shown(LOCKED), "the key started the count again");

    // The window holds the session awake from I to the next I.
    host.key("i");
    host.run(&["settle"]);
    host.pause(30 * MINUTE);
    assert!(!host.shown(LOCKED), "a film plays");
    host.key("i");
    host.run(&["settle"]);
    host.pause(9 * MINUTE + 50_000);
    assert!(!host.shown(LOCKED), "the ten minutes start as it stops");
    host.pause(11_000);
    host.run(&["settle"]);
    host.wait(LOCKED);
    host.close();
}
