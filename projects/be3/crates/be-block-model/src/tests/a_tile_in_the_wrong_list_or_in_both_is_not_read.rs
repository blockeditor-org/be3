use super::*;
use be_wasm_schema::{Key, Writer};

/// A picture whose grid of one tile, a byte a cell, holds `tiles` and `flat`, each at the first
/// column and row.
fn stored(tiles: &[&[u8]], flat: &[&[u8]]) -> Grid<[u8; 1]> {
    let mut grid = Writer::new();
    grid.field(Key::new(1), &1_u8).expect("it encodes");
    grid.field(Key::new(4), &64_u32).expect("it encodes");
    grid.field(Key::new(5), &64_u32).expect("it encodes");
    for (field, held) in [(6, tiles), (7, flat)] {
        let mut list = Writer::new();
        list.list_header(Wire::Message, held.len());
        for cells in held {
            let mut tile = Writer::new();
            tile.raw_field(Key::new(3), Wire::Bytes, cells);
            list.raw_value(Wire::Message, &tile.into_bytes());
        }
        if !held.is_empty() {
            grid.raw_field(Key::new(field), Wire::List, &list.into_bytes());
        }
    }
    let mut document = Writer::new();
    document.raw_field(Key::new(1), Wire::Message, &grid.into_bytes());
    let bytes = part(Wire::Message, &document.into_bytes());
    let picture = Document::<Picture>::from_bytes(&bytes).expect("the bytes decode");
    picture.root().pixels
}

#[test]
fn a_tile_in_the_wrong_list_or_in_both_is_not_read() {
    let one = [&[1, 64, 9][..], &[0; 63]].concat();
    let many: Vec<u8> = (0..64 * 64).map(|at| at as u8 | 1).collect();
    assert_eq!(stored(&[], &[&one]).get(5, 5), Some([9]));
    assert_eq!(stored(&[&many], &[]).get(6, 0), Some([7]));
    let blank = Grid::default();
    assert_eq!(stored(&[&[9; 64 * 64]], &[]), blank, "flat among the raw");
    assert_eq!(stored(&[&[0; 64 * 64]], &[]), blank, "blank");
    assert_eq!(stored(&[&many], &[&one]), blank, "in both");
    assert_eq!(stored(&[], &[&one, &one]), blank, "twice");
}
