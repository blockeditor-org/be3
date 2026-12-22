use be_sdk_beui::worker::Work;
use be_worker_map_tiles::Tiles;

use super::*;

/// A tile that stops the rasterizer fails, and the map says why: the tiles sent after it are drawn.
#[test]
fn a_tile_the_rasterizer_fails_on_fails_alone() {
    let mut editor = editor();
    let mut tiles = Tiles::default();
    let mut failed = false;
    editor.serve_worker(be_worker_map::TILES, move |job| {
        if !std::mem::replace(&mut failed, true) {
            return Err("the rasterizer could not draw this tile".to_owned());
        }
        Ok(tiles.run(job))
    });

    let mut served = Vec::new();
    loop {
        for (fetch, url) in requested_tiles(&mut editor) {
            serve(&mut editor, &fetch, ocean_tile());
            served.push(tile_test_id(&url));
        }
        let ids = served.clone();
        editor.settle_until("all but the failed tile to be drawn", |editor| {
            editor.has_fetches()
                || ids.iter().filter(|id| tile_drawn(editor, id)).count() + 1 >= ids.len()
        });
        if !editor.has_fetches() {
            break;
        }
    }

    assert_eq!(served.len(), 16);
    let drawn = served.iter().filter(|id| tile_drawn(&editor, id)).count();
    assert_eq!(drawn, 15, "only the tile the rasterizer stopped on fails");
    assert_eq!(
        editor.label("map.error"),
        "the rasterizer could not draw this tile",
        "the map says why"
    );
}
