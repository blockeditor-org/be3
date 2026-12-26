use super::*;

#[test]
fn locks_the_screen_on_super_l() {
    // Under `--desktop` be-host runs the screen lock, which Super+L locks: the root asks the
    // host to lock on Super+L, and shows the host's lock (its user; headless be-host offers no
    // power actions) on its own lock screen, over the desktop shell. What is typed from then on is
    // the password's, before the lock screen shows too.
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    host.run(&["--no-settle", "key", "super+l"]);
    host.type_text("hunter2");
    host.run(&["settle"]);
    host.snapshot("be_root_locks_the_screen_on_super_l");
    host.close();
}
