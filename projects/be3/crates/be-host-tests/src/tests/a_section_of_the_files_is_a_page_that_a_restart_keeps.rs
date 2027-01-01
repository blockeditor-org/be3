use super::*;

/// Recently Deleted opens from its row over the files, with its own name and no folder above it, is there after a restart without the network, and goes back as any page does.
#[test]
fn a_section_of_the_files_is_a_page_that_a_restart_keeps() {
    let server = server();
    let mut host = HostTest::device(&server.account("Dev"));
    makes_a_folder(&mut host, "Old plans");
    let more = row_part(&mut host, "Old plans", "more");
    host.click(&more);
    host.click("MenuItem \"Delete\"");
    host.gone("TreeItem \"Old plans\"");
    host.double_click("#file-tree.unfiled.row");
    lists_what_is_in(&mut host, "Unfiled");
    host.click("#dock.files.back");
    host.gone("#file-tree.title");
    host.run(&["click", "#file-tree.shared.row", "right"]);
    host.click("#file-tree.open-in-new-tab");
    host.wait("Tab \"Shared with me\"");
    host.wait("Label value=\"Shared with me\" #file-tree.title");
    assert!(
        !host.shown("Button \"Settings\""),
        "no place above it is named, though it is kept in the settings"
    );
    host.double_click("#file-tree.deleted.row");
    host.wait("Label value=\"Recently Deleted\" #file-tree.title");
    host.wait("TreeItem \"Old plans\"");
    host.wait("Tab \"Recently Deleted\"");
    host.snapshot("recently_deleted_open_over_the_files");
    host.synced();
    host.offline();
    host.restart();
    host.wait("Label value=\"Recently Deleted\" #file-tree.title");
    host.wait("TreeItem \"Old plans\"");
    host.restart_on_a_phone("Label value=\"Recently Deleted\" #file-tree.title");
    host.wait("TreeItem \"Old plans\"");
    host.snapshot("recently_deleted_on_a_phone");
    host.click(FOLDER);
    host.wait("SearchInput \"Search files\"");
    host.close();
}
