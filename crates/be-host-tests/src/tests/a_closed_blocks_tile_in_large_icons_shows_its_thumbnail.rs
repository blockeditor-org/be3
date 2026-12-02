use super::*;

const SHAPE: &str = "GenericContainer #infinite-canvas.entity.";

/// A block shown as a tile in Large icons, its editor closed, is drawn once by its editor's
/// preview view and kept as its thumbnail (plans/file_tree_thumbnails.md), which the tile shows
/// as a picture in place of its icon.
#[test]
fn a_closed_blocks_tile_in_large_icons_shows_its_thumbnail() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    let stage = host.place("#infinite-canvas.canvas");
    let at = |(x, y): (f32, f32)| format!("{:.0},{:.0}", stage.0 + stage.2 * x, stage.1 + stage.3 * y);
    host.click("#infinite-canvas.dock.tool.Rectangle");
    host.run(&["drag", &at((0.3, 0.3)), &at((0.6, 0.6))]);
    host.wait(SHAPE);
    host.click("Button \"Close tab\"");
    host.gone("#infinite-canvas.canvas");

    // My files, zoomed into, shows its blocks as tiles.
    host.click("TreeItem \"My files\"");
    host.wait("#file-tree.view");
    host.click("#file-tree.view");
    host.click("#file-tree.display.large-icons");
    host.run(&["settle"]);
    host.run(&["settle"]);
    host.snapshot("a_closed_blocks_tile_in_large_icons_shows_its_thumbnail");
    host.close();
}
