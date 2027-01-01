use super::*;

/// The files go on beside it. Its path is that of the folder, also once that is moved, and it says
/// so once it is deleted.
#[test]
fn a_folder_open_in_a_tab_of_its_own_follows_its_folder() {
    let mut host = HostTest::start(Options::default());
    for name in ["Archive", "Plans"] {
        makes_a_folder(&mut host, name);
    }
    let menu = row_menu(&mut host, "Plans");
    host.click(&menu);
    host.click("#file-tree.open-in-new-tab");
    host.wait("Tab \"Plans\"");
    host.wait(&title_of("Plans"));
    assert!(host.shown("SearchInput \"Search files\""));
    assert!(!host.shown("Button \"Open Archive\""));

    drag_row(&mut host, "TreeItem \"Plans\"", "TreeItem \"Archive\"");
    host.synced();
    host.wait("Button \"Open Archive\"");
    host.snapshot("a_folder_open_in_a_tab_of_its_own_follows_its_folder");

    let unfolds = row_part(&mut host, "Archive", "chevron");
    host.click(&unfolds);
    host.run(&["click", "#file-tree.files > TreeItem \"Plans\"", "right"]);
    host.click("MenuItem \"Delete\"");
    host.synced();
    host.wait("#workspace.deleted.restore");
    host.click("#workspace.deleted.restore");
    host.synced();
    host.gone("#workspace.deleted.restore");
    host.wait(&title_of("Plans"));
    host.close();
}
