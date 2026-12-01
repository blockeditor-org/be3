use super::*;

#[test]
fn the_tile_grid_sample_moves_between_tiles_and_takes_a_paste() {
    // Tall enough to show the tile grid without scrolling the page.
    let mut test = alone(Vec2::new(1100.0, 1000.0), Page::Tree);
    test.frame(Vec::new());
    reveal(&mut test, "demo.tiles.pasted");
    test.frame(Vec::new());

    test.click("demo.tiles.0");
    test.frame(Vec::new());
    assert!(
        focused(&test, "demo.tiles.0"),
        "a press focuses and selects a tile"
    );
    press_key(&mut test, beui::Key::ArrowRight);
    assert!(
        focused(&test, "demo.tiles.1"),
        "the arrows move along the tiles"
    );

    test.frame(vec![beui::Input::Paste(beui::ClipItem::text("a note"))]);
    assert_eq!(
        test.label("demo.tiles.pasted"),
        "Pasted \u{201c}a note\u{201d} on Music",
        "a paste reaches the grid with the focused tile's key"
    );
    test.snapshot("tile_grid_sample_after_a_paste");
}
