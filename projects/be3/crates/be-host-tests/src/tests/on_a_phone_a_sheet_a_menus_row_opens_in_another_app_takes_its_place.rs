use super::*;

/// Frames the other app may take to show its sheet.
const FRAMES: usize = 60;

/// The files' New menu opens the picker, and a row's menu the rename form: both are sheets the
/// workspace draws, and open while the files' own sheet closes. In every frame between a sheet
/// shows, though the picker first asks its host for the name of the place it adds to.
#[test]
fn on_a_phone_a_sheet_a_menus_row_opens_in_another_app_takes_its_place() {
    let mut host = HostTest::start(Options::default());
    host.run(&["resize", "390x844"]);
    host.wait("TreeItem \"My files\"");
    host.run(&["tap", NEW]);
    host.wait_still("#sheet.handle");
    takes_the_place(&mut host, NEW_IN_MY_FILES, "#picker.more");
    host.record();
    host.key("Escape");
    host.gone("#sheet.handle");

    host.run(&[
        "tap",
        "#file-tree.6d792d66-696c-6573-2d6f-662d61636374.more",
    ]);
    host.wait_still("#sheet.handle");
    takes_the_place(&mut host, "MenuItem \"Icon and color…\"", "#rename.search");
    host.snapshot("on_a_phone_a_sheet_a_menus_row_opens_in_another_app_takes_its_place");
    host.close();
}

/// Taps `row` of the sheet's menu, and steps until `opens`, in the sheet it opens, shows.
fn takes_the_place(host: &mut HostTest, row: &str, opens: &str) {
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "tap", row]);
    let shown = (0..FRAMES).any(|frame| {
        let tree = host.tree();
        assert!(
            tree.contains("sheet.handle"),
            "no sheet shows in frame {frame} after {row}:\n{tree}"
        );
        host.shown(opens)
    });
    assert!(shown, "{opens} took more than {FRAMES} frames");
    host.run(&["step", "off"]);
    host.wait(opens);
    host.wait_still("#sheet.handle");
}
