use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Drawn {
    pixels: Grid<[u8; 4]>,
    title: String,
}

/// A save hashes the parts it has not hashed before: a layer's pixels are as they were where
/// something else was edited, and one dot is a tile or two.
#[test]
fn a_text_typed_beside_a_grid_hashes_none_of_its_tiles() {
    let bounds = Bounds::new(0, 0, 512, 512);
    let mut cases = Cases(0x7_11e5);
    let mut pixels = Grid::new(bounds);
    for (x, y) in bounds.points() {
        pixels.set(x, y, [cases.below(255) as u8, x as u8, y as u8, 255]);
    }
    let mut document = Document::new(&Drawn {
        pixels,
        title: "one".to_owned(),
    });
    let hashed = |document: &Document<Drawn>| {
        let before = crate::parts::counted::hashed();
        let parts = document.to_parts();
        let hashed = crate::parts::counted::hashed() - before;
        let whole = document.root();
        assert_eq!(parts, Document::new(&whole).to_parts(), "as split afresh");
        hashed
    };
    assert!(hashed(&document) >= 64);
    document.apply(&Drawn::TITLE.set(ObjectId::ROOT, &"two".to_owned()).into());
    assert_eq!(hashed(&document), 0);
    let dot = Drawn::PIXELS.paint(ObjectId::ROOT, [(100, 100, [1, 2, 3, 4])]);
    document.apply(&dot.into());
    assert!(hashed(&document) <= 2);
}
