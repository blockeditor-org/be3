use super::*;

const MENU: &str = "#file-tree.6d792d66-696c-6573-2d6f-662d61636374.more";

/// Frames the other app may take to show its sheet.
const FRAMES: usize = 60;

/// A row's menu opens the picker and the rename form: both are sheets the
/// workspace draws, and open while the files' own sheet closes. A sheet shows in every frame
/// between.
#[test]
fn on_a_phone_a_sheet_a_menus_row_opens_in_another_app_takes_its_place() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    host.wait("TreeItem \"My files\"");
    host.run(&["tap", MENU]);
    host.wait_still("#sheet.handle");
    host.run(&["tap", "#file-tree.more"]);
    host.wait_still("#file-tree.add");
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "tap", "#file-tree.add"]);
    shows_in_its_place(&mut host, "#picker.page");
    host.record();
    host.key("Escape");
    host.pause(600);
    host.gone("#sheet.handle");

    host.run(&["tap", MENU]);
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
