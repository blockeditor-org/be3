use super::*;

/// The theme dims nothing, so the root lists no layer beneath an app's sheet: a press beside it is
/// the sheet's all the same.
#[test]
fn on_e_paper_a_press_beside_a_sheet_closes_it_and_nothing_beneath_hears_it() {
    let mut host = HostTest::start(Options {
        epaper: true,
        ..Options::default()
    });
    let menu = row_menu(&mut host, "My files");
    tap(&mut host, &menu);
    host.wait("#file-tree.section.add");
    tap(&mut host, "#workspace.files.menu");
    host.gone("#file-tree.section.add");
    host.run(&["settle"]);
    let tree = host.tree();
    assert!(
        !tree.contains("#workspace.files.menu.child"),
        "the button beneath the press opened its menu\n{tree}"
    );
    host.close();
}
