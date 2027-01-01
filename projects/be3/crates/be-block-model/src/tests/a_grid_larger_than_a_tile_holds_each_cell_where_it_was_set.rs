use super::*;

/// Cells on both sides of a tile's edges, and of zero, stay at their coordinates through other
/// bounds, bytes and a merge.
#[test]
fn a_grid_larger_than_a_tile_holds_each_cell_where_it_was_set() {
    let color = |x: i32, y: i32| [x.rem_euclid(251) as u8, y.rem_euclid(241) as u8 | 1];
    let filled = |bounds: Bounds| {
        let mut grid = Grid::<[u8; 2]>::new(bounds);
        for (x, y) in bounds.points() {
            grid.set(x, y, color(x, y));
        }
        grid
    };
    let bounds = Bounds::new(-70, -1, 200, 130);
    let grid = filled(bounds);
    for (x, y) in bounds.points() {
        assert_eq!(grid.get(x, y), Some(color(x, y)));
    }
    let rows: Vec<u8> = bounds.points().flat_map(|(x, y)| color(x, y)).collect();
    assert_eq!(grid.bytes(), rows);

    let base = Document::new(&Everything {
        pixels: grid,
        ..Everything::default()
    });
    let read = Document::<Everything>::from_bytes(&base.to_bytes()).expect("it reads back");
    assert_eq!(read, base);

    let cropped = Bounds::new(-64, 3, 128, 61);
    let reshape = |document: &Document<Everything>, bounds| {
        let mut reshaped = document.clone();
        reshaped.apply(&Everything::PIXELS.reshape(ObjectId::ROOT, bounds).into());
        reshaped
    };
    assert_eq!(reshape(&base, cropped).root().pixels, filled(cropped));
    let step = (base.step(&Everything::PIXELS.reshape(ObjectId::ROOT, cropped).into()))
        .expect("it crops something");
    let mut undone = reshape(&base, cropped);
    undone.apply(&step.undo());
    assert_eq!(undone, base);

    let painted = |x, y| {
        let mut painted = base.clone();
        let cells = [(x, y, [9, 9])];
        painted.apply(&Everything::PIXELS.paint(ObjectId::ROOT, cells).into());
        painted
    };
    let (merged, conflicts) = Document::merge(&base, &painted(-1, 63), &painted(0, 64));
    let mut both = filled(bounds);
    both.set(-1, 63, [9, 9]);
    both.set(0, 64, [9, 9]);
    assert_eq!((merged.root().pixels, conflicts), (both, 0));
}
