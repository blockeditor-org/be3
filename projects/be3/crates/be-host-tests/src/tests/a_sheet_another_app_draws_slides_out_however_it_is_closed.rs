use super::*;

const FRAME: u32 = 16;

/// Closes the sheet showing `row` with `command` and steps until it is gone: it sinks from where
/// it stood until all but none of it is in sight.
fn slides_out(host: &mut HostTest, row: &str, command: &[&str]) {
    host.wait(row);
    host.wait_still("#sheet.handle");
    let (_, stood, _, _) = host.place("#sheet.handle");
    host.run(&["step", "on"]);
    host.run(&[&["--no-settle"], command].concat());
    let mut at = vec![stood];
    while host.shown("#sheet.handle") {
        at.push(host.place("#sheet.handle").1);
        host.pause(FRAME);
        assert!(at.len() < 60, "{command:?} never closed it: {at:?}");
    }
    assert!(
        at.len() > 5 && at.is_sorted() && at.last().is_some_and(|last| *last > 700.0),
        "{command:?} has the sheet of {row} slide out: {at:?}"
    );
    host.run(&["step", "off"]);
    host.gone(row);
}

/// The host's menu is the root's, the rename form and the picker are the workspace's, and each is
/// placed by the app it was asked in, which takes it away once it is done with.
#[test]
fn a_sheet_another_app_draws_slides_out_however_it_is_closed() {
    let mut host = HostTest::start(Options::default());
    host.run(&["resize", "390x800"]);
    host.wait("TreeItem \"My files\"");
    for close in [&["key", "Escape"][..], &["tap", "200,40"], &["back"]] {
        host.click("#file-tree.host-menu");
        slides_out(&mut host, "#host.menu.status", close);
    }

    host.run(&["tap", NEW]);
    host.wait_still("#sheet.handle");
    host.run(&["tap", NEW_IN_MY_FILES]);
    slides_out(&mut host, "#picker.more", &["tap", "200,40"]);

    host.run(&[
        "tap",
        "#file-tree.6d792d66-696c-6573-2d6f-662d61636374.more",
    ]);
    host.wait_still("#sheet.handle");
    host.run(&["tap", "MenuItem \"Icon and color…\""]);
    slides_out(
        &mut host,
        "#rename.search",
        &["swipe", "200,300", "200,700"],
    );
    host.close();
}
