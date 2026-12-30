use super::*;

const DISCARD: &str = "AlertDialog \"Discard unsaved changes?\"";
const INVITATIONS: &str = "Dialog \"Invitations\"";
const EXPIRED: &str = "AlertDialog \"Session expired\"";

/// The root asks before what would lose changes the device has not saved yet, its storage held as
/// a slow disk would (drive's `store hold`): closing asks, and Discard and close closes. Switching
/// organizations keeps them, and asks nothing. An administrator's invitations list what is
/// pending, and a new link shows once, to copy, and is listed revoked once revoked; Share hands it
/// to the platform's share sheet where there is one. An account whose sign-in the server ended
/// asks to sign in again, and Not now leaves for the accounts.
#[test]
fn the_root_asks_before_discarding_unsaved_changes_or_a_sign_in_that_ended_and_lists_invitations() {
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes");
    host.run(&["settle"]);

    // Switching organizations while a change is unsaved asks nothing, and keeps it.
    host.run(&["store", "hold"]);
    host.run(&["--no-settle", "type", "!"]);
    host.run(&["--no-settle", "click", "#dock.files.menu"]);
    host.run(&["--no-settle", "pause", "500"]);
    let account = "#dock.files.menu.child.file-tree.host-menu";
    host.run(&["--no-settle", "click", account]);
    host.run(&["--no-settle", "wait", "#host.menu.switch-organization"]);
    host.run(&["--no-settle", "click", "#host.menu.switch-organization"]);
    host.run(&["store", "now"]);
    host.click("Button \"Personal\"");
    host.wait("Label value=\"Notes!\"");

    // An administrator's invitations: none, then a new link, shown once, which the list holds
    // until it is revoked.
    create_organization(&mut host, "Team");
    host.run(&["settle"]);
    files_does(&mut host, "host-menu");
    host.click("#host.menu.invitations");
    host.wait(INVITATIONS);
    host.wait("Label value=\"No invitations yet.\"");
    host.click("Button \"New invite link\"");
    host.wait("#host.invite.link");
    host.click("Button \"Copy link\"");
    let copied = host.run(&["clipboard"]);
    assert!(copied.contains("#"), "the link is copied: {copied}");
    assert!(
        !host.shown("#host.invite.share"),
        "with no share sheet to hand it to, the link has no Share"
    );
    host.click("Button \"Done\"");
    host.wait("Button \"Revoke\"");
    host.crop(INVITATIONS);
    host.snapshot("the_root_lists_an_administrators_invitations");
    host.click("Button \"Revoke\"");
    host.wait("Label value=\"Revoked · made by Dev");
    host.gone("Button \"Revoke\"");
    host.key("Escape");
    host.gone(INVITATIONS);

    // Where the window has a share sheet, a link is shared with it too.
    host.restart_with_share_sheet();
    files_does(&mut host, "host-menu");
    host.click("#host.menu.invitations");
    host.click("Button \"New invite link\"");
    host.wait("#host.invite.share");
    assert_eq!(asked_of_host(&host, "share"), 0, "nothing is shared yet");
    host.click("#host.invite.share");
    host.run(&["settle"]);
    assert!(
        asked_of_host(&host, "share") > u64::try_from(copied.trim().len()).unwrap_or(0),
        "the root hands its host the link to share"
    );
    host.click("Button \"Done\"");
    host.key("Escape");
    host.gone(INVITATIONS);

    // The server ends the account's sign-in while its organization is open: the stack's
    // connection, cut, finds the account's token refused as it connects again, and the root asks
    // to sign in again, with nothing else asked of the server.
    server.end_sessions(&dev);
    host.wait(EXPIRED);
    host.crop(EXPIRED);
    host.snapshot("the_root_asks_to_sign_in_again_once_a_sign_in_ended");
    host.click("Button \"Not now\"");
    host.gone(EXPIRED);
    host.wait("Label value=\"Choose an account to continue.\"");
    host.close();

    // Closing while a change is unsaved asks first; Discard and close closes.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["store", "hold"]);
    host.run(&["--no-settle", "type", "Notes"]);
    host.run(&["--no-settle", "click", "#dock.files.menu"]);
    host.run(&["--no-settle", "pause", "500"]);
    let account = "#dock.files.menu.child.file-tree.host-menu";
    host.run(&["--no-settle", "click", account]);
    host.run(&["--no-settle", "pause", "500"]);
    host.run(&["--no-settle", "click", "#host.menu.close"]);
    host.run(&["--no-settle", "pause", "1100"]);
    host.run(&["--no-settle", "wait", DISCARD]);
    host.crop(DISCARD);
    host.snapshot_unsettled("the_root_asks_before_discarding_unsaved_changes");
    host.run(&["--no-settle", "click", "Button \"Discard and close\""]);
    // The disk catches up meanwhile, and the host, closing, stops once it saved.
    host.stops_after(&["store", "now"]);
}
