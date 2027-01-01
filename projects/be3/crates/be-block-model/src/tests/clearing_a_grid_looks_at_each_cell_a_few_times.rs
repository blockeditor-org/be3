use super::*;

/// Whether a tile is blank is asked once when all its cells were cleared, not after each: the
/// latter would read a layer of 2048 by 2048 some four thousand times over.
#[test]
fn clearing_a_grid_looks_at_each_cell_a_few_times() {
    let bounds = Bounds::new(0, 0, 256, 256);
    let mut pixels = Grid::new(bounds);
    for (x, y) in bounds.points() {
        pixels.set(x, y, [1 + (x + y) as u8 % 9]);
    }
    let document = Document::new(&Picture { pixels });
    let clear = Picture::PIXELS.paint(ObjectId::ROOT, bounds.points().map(|(x, y)| (x, y, [0])));

    let scanned = || crate::grid::counted::SCANNED.with(std::cell::Cell::get);
    let before = scanned();
    let step = document.step(&clear.clone().into()).expect("it clears");
    let mut cleared = document.clone();
    cleared.apply(&clear.into());
    let looked = scanned() - before;
    assert!(looked <= 8 * bounds.area(), "{looked} bytes");

    assert_eq!(cleared.root().pixels, Grid::new(bounds));
    cleared.apply(&step.undo());
    assert_eq!(cleared, document);
}
