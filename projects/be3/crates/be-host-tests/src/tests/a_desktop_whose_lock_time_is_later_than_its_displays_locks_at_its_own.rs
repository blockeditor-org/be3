use super::*;

const MINUTE: u32 = 60_000;

/// The displays going off first neither locks a session set to lock later nor starts its count
/// again: it locks at its own time.
#[test]
fn a_desktop_whose_lock_time_is_later_than_its_displays_locks_at_its_own() {
    let mut host = HostTest::start(Options {
        desktop: true,
        // The compositor, which counts how long nobody used the session, runs on a device.
        gpu: true,
        ..Options::default()
    });
    const LOCKED: &str = "TextInput \"Password\"";
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.click("Tab \"Settings\"");
    host.click("#settings.display");
    host.click("#display.lock-after");
    // Fifteen minutes, the displays going off after ten.
    host.key("Home");
    for _ in 0..5 {
        host.key("Down");
    }
    host.key("Enter");
    host.wait("Lock now applies on your devices");
    host.run(&["settle"]);

    host.pause(14 * MINUTE + 50_000);
    assert!(!host.shown(LOCKED));
    host.pause(11_000);
    host.run(&["settle"]);
    host.wait(LOCKED);
    host.close();
}
