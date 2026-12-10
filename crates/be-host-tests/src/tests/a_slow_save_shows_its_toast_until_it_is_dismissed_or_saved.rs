use super::*;

const TOAST: &str = "Status \"Saving changes…";
const DISMISS: &str = "Button \"Dismiss\" #toast.18446744073709551615.dismiss";

/// Whether the slow save's toast shows now.
fn toast_shows(host: &mut HostTest) -> bool {
    host.run(&["--no-settle", "tree"]).contains(TOAST)
}

/// While the device's storage holds what is typed (drive's `store hold`, as a slow disk would),
/// the root shows the slow save's toast once the changes stayed unsaved a few seconds since the
/// last save: a save finishing starts the wait again. Dismissed, it stays dismissed while the
/// same changes are unsaved, and shows again once a save finished and the next is slow too.
#[test]
fn a_slow_save_shows_its_toast_until_it_is_dismissed_or_saved() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes");

    host.run(&["store", "hold"]);
    host.run(&["--no-settle", "type", "!"]);
    host.run(&["--no-settle", "pause", "3000"]);
    assert!(
        !toast_shows(&mut host),
        "while saving is not yet slow, no toast shows"
    );
    // A save finishing just before the wait is up starts it afresh.
    host.run(&["store", "now"]);
    host.run(&["store", "hold"]);
    host.run(&["--no-settle", "type", "?"]);
    host.run(&["--no-settle", "pause", "2000"]);
    assert!(
        !toast_shows(&mut host),
        "a save finishing restarted the wait, so none shows once the first would have been up"
    );
    host.run(&["--no-settle", "pause", "3000"]);
    assert!(
        toast_shows(&mut host),
        "once changes stayed unsaved that long since the last save, it shows"
    );
    // It slides in from the side and comes to rest within a second.
    host.run(&["--no-settle", "pause", "1000"]);
    host.snapshot_unsettled("a_slow_save_shows_its_toast_until_it_is_dismissed_or_saved");

    // Dismissed, it slides off and stays dismissed while the changes are still unsaved.
    host.run(&["--no-settle", "click", DISMISS]);
    host.run(&["--no-settle", "pause", "1000"]);
    assert!(!toast_shows(&mut host), "its dismiss button dismisses it");
    host.run(&["--no-settle", "pause", "8000"]);
    assert!(
        !toast_shows(&mut host),
        "dismissed, it stays dismissed while still unsaved"
    );

    // Saved, then slow again, it shows again.
    host.run(&["store", "now"]);
    host.wait("Label value=\"Notes!?\"");
    host.run(&["store", "hold"]);
    host.run(&["--no-settle", "type", "!"]);
    host.run(&["--no-settle", "pause", "6000"]);
    assert!(
        toast_shows(&mut host),
        "saved and slow again, it shows again"
    );
    host.run(&["store", "now"]);
    host.close();
}
