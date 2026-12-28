use super::*;

/// The theme dims nothing, so the root lists no layer beneath an app's sheet: a press beside it is
/// the sheet's all the same.
#[test]
fn on_e_paper_a_press_beside_a_sheet_closes_it_and_nothing_beneath_hears_it() {
    let mut host = HostTest::start(Options {
        epaper: true,
        ..Options::default()
    });
    tap(&mut host, NEW);
    host.wait(NEW_IN_MY_FILES);
    host.run(&["tap", "#file-tree.host-menu"]);
    host.gone(NEW_IN_MY_FILES);
    host.run(&["settle"]);
    let tree = host.tree();
    assert!(
        !tree.contains("#host.menu.switch-session"),
        "the button beneath the press opened its menu\n{tree}"
    );
    host.close();
}
