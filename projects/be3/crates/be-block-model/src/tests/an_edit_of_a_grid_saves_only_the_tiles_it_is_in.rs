use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Layer {
    pixels: Grid<[u8; 4]>,
}

/// The bytes of the parts `document` has that `before` has not.
fn anew(document: &Document<Layer>, before: &Document<Layer>) -> usize {
    let held = before.to_parts();
    let held: Vec<_> = held.all().iter().map(|part| part.hash()).collect();
    let parts = document.to_parts();
    let anew = (parts.all().into_iter()).filter(|part| !held.contains(&part.hash()));
    anew.map(|part| part.bytes().len()).sum()
}

/// A vertical line across a layer saves the column of tiles it crosses again and not the rest,
/// and what it leaves blank takes no room.
#[test]
fn an_edit_of_a_grid_saves_only_the_tiles_it_is_in() {
    let bounds = Bounds::new(-300, -300, 1024, 1024);
    let blank = Document::new(&Layer {
        pixels: Grid::new(bounds),
    });
    assert!(blank.to_bytes().len() < 200);

    let mut cases = Cases(0x51_7cc1);
    let mut pixels = Grid::new(bounds);
    for (x, y) in bounds.points() {
        pixels.set(
            x,
            y,
            [cases.below(255) as u8, cases.below(255) as u8, 7, 255],
        );
    }
    let full = Document::new(&Layer { pixels });
    let painted = |cells: Vec<(i32, i32, [u8; 4])>| {
        let mut document = full.clone();
        document.apply(&Layer::PIXELS.paint(ObjectId::ROOT, cells).into());
        document
    };
    let line = |color| (-300..724).map(|y| (100, y, color)).collect();

    // A tile is 16 KiB and a part of its own; what names the parts takes a few KiB more.
    assert!(anew(&painted(vec![(100, 100, [0; 4])]), &full) < 24 << 10);
    assert!(anew(&painted(line([1, 2, 3, 255])), &full) < 320 << 10);
    assert!(full.to_bytes().len() > 4 << 20);

    let mut erased = blank.clone();
    for color in [[1, 2, 3, 255], [0; 4]] {
        let cells: Vec<_> = line(color);
        erased.apply(&Layer::PIXELS.paint(ObjectId::ROOT, cells).into());
    }
    assert_eq!(erased.to_bytes(), blank.to_bytes());
}
