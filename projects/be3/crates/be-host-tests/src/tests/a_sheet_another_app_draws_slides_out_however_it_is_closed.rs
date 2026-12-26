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

/// Swipes away the sheet showing `row`, catches it with another finger while it slides out and
/// pushes it back up: it stays, where it stood.
fn is_caught(host: &mut HostTest, row: &str) {
    host.wait(row);
    host.wait_still("#sheet.handle");
    let (_, stood, _, _) = host.place("#sheet.handle");
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "swipe", "200,300", "200,500"]);
    host.pause(FRAME);
    let (_, left, _, _) = host.place("#sheet.handle");
    assert!(left > stood, "it slides out, from {stood} to {left}");
    let at = |y: f32| format!("0=200,{y}");
    host.run(&["--no-settle", "touch", "down", &at(left + 30.0)]);
    for step in 1..=5 {
        host.run(&[
            "--no-settle",
            "touch",
            "move",
            &at(left + 30.0 - 30.0 * step as f32),
        ]);
    }
    let (_, held, _, _) = host.place("#sheet.handle");
    host.pause(300);
    assert_eq!(host.place("#sheet.handle").1, held, "the finger holds it");
    host.run(&["--no-settle", "touch", "up"]);
    host.run(&["step", "off"]);
    host.pause(600);
    assert_eq!(host.place("#sheet.handle").1, stood, "and it rises again");
    host.wait(row);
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

    for close in [&["tap", "200,40"][..], &["key", "Escape"], &["back"]] {
        host.run(&["tap", NEW]);
        host.wait_still("#sheet.handle");
        host.run(&["tap", NEW_IN_MY_FILES]);
        slides_out(&mut host, "#picker.more", close);
    }

    for close in [
        &["swipe", "200,300", "200,700"][..],
        &["key", "Escape"],
        &["back"],
    ] {
        host.run(&[
            "tap",
            "#file-tree.6d792d66-696c-6573-2d6f-662d61636374.more",
        ]);
        host.wait_still("#sheet.handle");
        host.run(&["tap", "MenuItem \"Icon and color…\""]);
        is_caught(&mut host, "#rename.search");
        slides_out(&mut host, "#rename.search", close);
    }
    host.close();
}
