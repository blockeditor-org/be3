use super::*;
use be_wasm_schema::{Key, Writer};

#[test]
fn a_stored_grid_whose_size_overflows_reads_as_blank() {
    // cell_size, left, top, width and height, and no cells.
    let mut grid = Writer::new();
    grid.field(Key::new(1), &1_u8).expect("it encodes");
    grid.field(Key::new(4), &(1_u32 << 31)).expect("it encodes");
    grid.field(Key::new(5), &(1_u32 << 31)).expect("it encodes");
    let mut document = Writer::new();
    document
        .raw_field(Key::new(1), Wire::Message, &grid.into_bytes())
        .expect("it encodes");

    let picture = Document::<Picture>::from_bytes(&part(Wire::Message, &document.into_bytes()))
        .expect("the bytes decode");

    assert_eq!(picture.root().pixels.bounds(), Bounds::default());
}
