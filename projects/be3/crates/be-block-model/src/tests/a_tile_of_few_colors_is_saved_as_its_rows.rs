use super::*;
use crate::grid::rows::{pack, unpack};

const SIDE: usize = 64;

/// A tile whose cell at a column and row is `cell` of them.
fn tile<const N: usize>(cell: impl Fn(usize, usize) -> [u8; N]) -> Vec<u8> {
    let places = (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)));
    places.flat_map(|(x, y)| cell(x, y)).collect()
}

/// Bytes, each followed by as many rows that are the same as the one above.
fn rows(parts: &[(&[u8], usize)]) -> Vec<u8> {
    let part = |(bytes, same): &(&[u8], usize)| [bytes, &vec![0; *same][..]].concat();
    parts.iter().flat_map(part).collect()
}

/// These are saved: a failure means that the change is wrong, not the bytes.
#[test]
fn a_tile_of_few_colors_is_saved_as_its_rows() {
    let recorded = [
        // One color.
        (tile(|_, _| [9]), 1, rows(&[(&[1, 64, 9], 63)])),
        // A box of 3 by 2 cells at (2, 1), in four bytes a cell.
        (
            tile(|x, y| match (2..5).contains(&x) && (1..3).contains(&y) {
                true => [1, 2, 3, 255],
                false => [0; 4],
            }),
            4,
            rows(&[
                (&[], 1),
                (&[3, 2, 0, 0, 0, 0, 3, 1, 2, 3, 255, 59, 0, 0, 0, 0], 1),
                (&[1, 64, 0, 0, 0, 0], 60),
            ]),
        ),
        // Two halves, and a dot in the last corner.
        (
            tile(|x, y| match (x, y) {
                (63, 63) => [7, 0],
                (0..32, _) => [1, 1],
                _ => [2, 0],
            }),
            2,
            rows(&[
                (&[2, 32, 1, 1, 32, 2, 0], 62),
                (&[3, 32, 1, 1, 31, 2, 0, 1, 7, 0], 0),
            ]),
        ),
    ];
    for (cells, size, rows) in recorded {
        assert_eq!(pack(&cells, size).as_ref(), Some(&rows));
        assert_eq!(unpack(&rows, size), Some(cells));
    }

    let mut pixels = Grid::new(Bounds::new(0, 0, 64, 64));
    for (x, y) in pixels.bounds().points() {
        pixels.set(x, y, [9]);
    }
    let picture = Document::new(&Picture { pixels });
    let bytes = picture.to_bytes();
    let held = rows(&[(&[1, 64, 9], 63)]);
    assert!(bytes.windows(held.len()).any(|bytes| bytes == held));
}
