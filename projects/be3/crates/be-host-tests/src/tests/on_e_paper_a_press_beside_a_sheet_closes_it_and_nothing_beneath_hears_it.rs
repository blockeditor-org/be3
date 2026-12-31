use super::*;

/// The theme dims nothing, so the root lists no layer beneath an app's sheet: a press beside it is
/// the sheet's all the same.
#[test]
fn on_e_paper_a_press_beside_a_sheet_closes_it_and_nothing_beneath_hears_it() {
    let mut host = HostTest::start(Options {
        epaper: true,
        ..Options::default()
    });
    // Which the tree leaves out while the sheet is up.
    let (x, y, across, down) = host.place("#file-tree.tools.menu");
    let beside = format!("{:.0},{:.0}", x + across / 2.0, y + down / 2.0);
    let menu = row_menu(&mut host, "My files");
    tap(&mut host, &menu);
    host.wait("#file-tree.section.add");
    tap(&mut host, &beside);
    host.gone("#file-tree.section.add");
    host.run(&["settle"]);
    let tree = host.tree();
    assert!(
        !tree.contains("#file-tree.tools.menu."),
        "the button beneath the press opened its menu\n{tree}"
    );
    host.close();
}
