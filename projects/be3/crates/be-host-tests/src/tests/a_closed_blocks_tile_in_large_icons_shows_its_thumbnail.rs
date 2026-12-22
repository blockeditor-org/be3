use super::*;

const SHAPE: &str = "GenericContainer #infinite-canvas.entity.";

/// How many canvas editors the host's root has open (`drive running`).
fn canvases(host: &mut HostTest) -> usize {
    host.run(&["running"])
        .lines()
        .filter(|line| line.contains("infinite-canvas"))
        .count()
}

/// A block shown as a tile in Large icons, its editor closed, is drawn once by its editor's
/// preview view and kept as its thumbnail (projects/be3/guides/blocks/host.md), which the tile shows
/// as a picture in place of its icon, after a restart too.
#[test]
fn a_closed_blocks_tile_in_large_icons_shows_its_thumbnail() {
    let mut host = HostTest::start(Options {
        // A thumbnail is a texture.
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    let stage = host.place("#infinite-canvas.canvas");
    let at =
        |(x, y): (f32, f32)| format!("{:.0},{:.0}", stage.0 + stage.2 * x, stage.1 + stage.3 * y);
    host.click("#infinite-canvas.dock.tool.Rectangle");
    host.run(&["drag", &at((0.2, 0.2)), &at((0.4, 0.5))]);
    host.wait(SHAPE);
    // A second, apart from the first, so the picture fitted to them shows both.
    host.click("#infinite-canvas.dock.tool.Ellipse");
    host.run(&["drag", &at((0.55, 0.4)), &at((0.8, 0.7))]);
    host.run(&["settle"]);
    assert_eq!(
        canvases(&mut host),
        1,
        "the canvas's editor runs while its tab is open"
    );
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
    // Its picture was kept, and the editor that drew it closed: none stays open for the tile.
    assert_eq!(
        canvases(&mut host),
        0,
        "no canvas editor stays open once its picture is kept"
    );

    // Started again, the tile shows the thumbnail kept for it, with no editor drawing it.
    host.synced();
    host.restart();
    host.wait("ListBoxOption \"Canvas\"");
    host.run(&["settle"]);
    host.run(&["settle"]);
    host.snapshot("a_closed_blocks_tile_in_large_icons_shows_its_thumbnail_after_a_restart");
    assert_eq!(
        canvases(&mut host),
        0,
        "the kept picture shows with no editor drawing it"
    );

    // Open in a tab, its tile is drawn live, whether it was shown before or is shown anew, and
    // once the tab closes from its picture again.
    for (shown_anew, drawn) in [(false, None), (true, Some(((0.1, 0.7), (0.3, 0.9))))] {
        host.double_click("ListBoxOption \"Canvas\"");
        host.wait("#infinite-canvas.canvas");
        if shown_anew {
            for view in ["tree", "large-icons"] {
                host.click("#file-tree.view");
                host.click(&format!("#file-tree.display.{view}"));
                host.run(&["settle"]);
            }
        }
        if let Some((from, to)) = drawn {
            host.click("#infinite-canvas.dock.tool.Rectangle");
            host.run(&["drag", &at(from), &at(to)]);
        }
        host.run(&["settle"]);
        assert_eq!(canvases(&mut host), 2, "the tab's editor and the tile's");
        host.click("Button \"Close tab\"");
        host.gone("#infinite-canvas.canvas");
        host.run(&["settle"]);
        host.run(&["settle"]);
        assert_eq!(
            canvases(&mut host),
            0,
            "no canvas editor stays open for the tile once the tab closes"
        );
    }
    // With the shape drawn while it was open.
    host.snapshot("a_blocks_tile_shows_what_was_drawn_once_its_tab_closes");

    // Closed while the tile, shown anew, is still opening its editor.
    host.double_click("ListBoxOption \"Canvas\"");
    host.wait("#infinite-canvas.canvas");
    host.click("#file-tree.view");
    host.click("#file-tree.display.tree");
    host.click("#file-tree.view");
    host.run(&["--no-settle", "click", "#file-tree.display.large-icons"]);
    host.run(&["--no-settle", "click", "Button \"Close tab\""]);
    host.gone("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.run(&["settle"]);
    assert_eq!(canvases(&mut host), 0, "nor for one still opening then");
    host.close();
}
