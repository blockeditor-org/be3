use super::*;

const MINUTE: u32 = 60_000;

/// A time chosen for the lock alone is the one the session goes by from then on, sooner than the
/// screens go off.
#[test]
fn a_lock_time_chosen_in_settings_is_the_one_a_desktop_locks_at() {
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
    host.key("Home");
    for _ in 0..3 {
        host.key("Down");
    }
    host.key("Enter");
    host.wait("Lock now applies on your devices");
    host.run(&["settle"]);

    host.pause(4 * MINUTE + 50_000);
    assert!(!host.shown(LOCKED));
    host.pause(11_000);
    host.run(&["settle"]);
    host.wait(LOCKED);
    host.close();
}
