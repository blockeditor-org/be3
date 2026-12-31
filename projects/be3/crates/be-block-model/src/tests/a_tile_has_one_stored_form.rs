use super::*;
use crate::grid::rows::{pack, unpack};

/// Whatever is drawn in a tile reads back, and no other bytes read as a tile.
#[test]
fn a_tile_has_one_stored_form() {
    let mut cases = Cases(0xf1a7);
    let (mut packed, mut raw) = (0, 0);
    for _ in 0..300 {
        let size = 1 + cases.below(4) as usize;
        let mut cells = vec![0; 64 * 64 * size];
        // Boxes of a few colors over each other, or many specks.
        let (boxes, side) = match cases.chance(3) {
            true => (cases.below(1200), 3),
            false => (cases.below(30), 40),
        };
        for _ in 0..boxes {
            let [left, top] = [cases.below(64), cases.below(64)].map(|at| at as usize);
            let [right, bottom] = [left, top].map(|at| 64.min(at + 1 + cases.below(side) as usize));
            let color: Vec<u8> = (0..size).map(|_| cases.below(3) as u8).collect();
            for y in top..bottom {
                for x in left..right {
                    let at = (y * 64 + x) * size;
                    cells[at..at + size].copy_from_slice(&color);
                }
            }
        }
        if cells.iter().all(|byte| *byte == 0) {
            continue;
        }
        let Some(rows) = pack(&cells, size as u8) else {
            raw += 1;
            continue;
        };
        packed += 1;
        assert!(rows.len() <= cells.len() / 8);
        assert_eq!(unpack(&rows, size as u8), Some(cells));

        // Damaged, it is another tile written as that one is, or none.
        for _ in 0..20 {
            let mut damaged = rows.clone();
            let at = cases.below(rows.len() as u64) as usize;
            match cases.below(3) {
                0 => damaged[at] = cases.below(70) as u8,
                1 => damaged.truncate(at),
                _ => damaged.insert(at, cases.below(70) as u8),
            }
            if let Some(read) = unpack(&damaged, size as u8) {
                assert_eq!(pack(&read, size as u8), Some(damaged));
            }
        }
    }
    assert!(packed > 50 && raw > 50, "{packed} as rows, {raw} not");

    let same = [0; 63];
    let whole = |first: &[u8]| [first, &same[..]].concat();
    let refused = [
        (whole(&[1, 64, 0]), "blank"),
        (vec![0; 64], "blank"),
        (whole(&[2, 32, 9, 32, 9]), "runs that are one"),
        (whole(&[2, 64, 9, 0, 8]), "a run of nothing"),
        (whole(&[1, 63, 9]), "a short row"),
        (whole(&[1, 65, 9]), "a long row"),
        (
            [&[1, 64, 9, 1, 64, 9], &same[1..]].concat(),
            "a row said twice",
        ),
        ([&[1, 64, 9], &same[1..]].concat(), "too few rows"),
        ([&[1, 64, 9], &same[..], &[0]].concat(), "too many rows"),
        (vec![1; 64 * 64], "too long"),
    ];
    for (rows, why) in refused {
        assert_eq!(unpack(&rows, 1), None, "{why}");
    }
}
