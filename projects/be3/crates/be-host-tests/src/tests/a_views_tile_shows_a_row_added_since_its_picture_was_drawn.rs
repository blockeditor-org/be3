use super::*;

/// A view's rows are its database's, another block's: its picture is stale once those change,
/// though the view itself did not, and stays on this device, as whoever reads the view may not
/// read them.
#[test]
fn a_views_tile_shows_a_row_added_since_its_picture_was_drawn() {
    let server = server();
    let mut host = HostTest::drawn_device(&server.account("Dev"));
    add_to_my_files(&mut host, "Database");
    host.run(&["settle"]);
    host.click("#database-view.views.new");
    host.run(&["settle"]);
    host.click("#dock.tab.3.close");
    host.click("TreeItem \"My files\"");
    files_arranged(&mut host, "display.large-icons");
    host.run(&["settle"]);
    host.snapshot("a_views_tile_shows_no_row");

    host.click("Tab \"Database\"");
    host.click("#database-view.new");
    host.run(&["settle"]);
    host.click("#dock.tab.2.close");
    host.synced();
    host.run(&["settle"]);
    host.snapshot("a_views_tile_shows_a_row_its_table_got");
    host.close();
}
