use super::*;

/// Frames the other app may take to show its sheet.
const FRAMES: usize = 60;

/// Frames its sheet is kept from showing for.
const HELD: usize = 30;

/// The files' New menu opens the picker, and a row's menu the rename form: both are sheets the
/// workspace draws, and open while the files' own sheet closes. In every frame between a sheet
/// shows, also while the picker draws but has yet to hear the name of the place it adds to.
#[test]
fn on_a_phone_a_sheet_a_menus_row_opens_in_another_app_takes_its_place() {
    let mut host = HostTest::start(Options::default());
    host.run(&["resize", "390x844"]);
    host.wait("TreeItem \"My files\"");
    host.run(&["tap", NEW]);
    host.wait_still("#sheet.handle");
    host.run(&["step", "on"]);
    host.run(&["store", "hold"]);
    host.run(&["--no-settle", "tap", NEW_IN_MY_FILES]);
    for frame in 0..HELD {
        a_sheet_shows(&mut host, frame);
        assert!(!host.shown("#picker.more"), "the name is held");
    }
    host.run(&["store", "now"]);
    shows_in_its_place(&mut host, "#picker.more");
    host.record();
    host.key("Escape");
    host.gone("#sheet.handle");

    host.run(&[
        "tap",
        "#file-tree.6d792d66-696c-6573-2d6f-662d61636374.more",
    ]);
    host.wait_still("#sheet.handle");
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "tap", "MenuItem \"Icon and color…\""]);
    shows_in_its_place(&mut host, "#rename.search");
    host.snapshot("on_a_phone_a_sheet_a_menus_row_opens_in_another_app_takes_its_place");
    host.close();
}

fn a_sheet_shows(host: &mut HostTest, frame: usize) {
    let tree = host.tree();
    assert!(
        tree.contains("sheet.handle"),
        "no sheet shows in frame {frame}:\n{tree}"
    );
}

/// Steps until `opens`, in the sheet the other app opens, shows, a sheet showing all the while.
fn shows_in_its_place(host: &mut HostTest, opens: &str) {
    let shown = (0..FRAMES).any(|frame| {
        a_sheet_shows(host, frame);
        host.shown(opens)
    });
    assert!(shown, "{opens} took more than {FRAMES} frames");
    host.run(&["step", "off"]);
    host.wait(opens);
    host.wait_still("#sheet.handle");
}
