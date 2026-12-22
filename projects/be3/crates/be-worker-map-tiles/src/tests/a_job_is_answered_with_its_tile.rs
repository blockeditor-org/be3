use super::*;

#[test]
fn a_job_is_answered_with_its_tile() {
    let mut tiles = Tiles::default();
    let mut run = |zoom, x, body| {
        let id = TileId { zoom, x, y: 0 };
        tiles.run(Job {
            id,
            source: id,
            body,
        })
    };

    let raster = run(0, 0, Vec::new()).expect("an empty tile is drawn");
    assert_eq!(raster.pixels.len(), TILE_PIXELS * TILE_PIXELS * 4);
    assert!(raster.labels.is_empty());
    assert!(run(1, 1, vec![0x1f, 0x8b, 0]).is_err(), "not a tile");
}
