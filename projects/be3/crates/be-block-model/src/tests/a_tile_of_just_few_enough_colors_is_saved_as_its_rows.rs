use crate::grid::rows::{pack, unpack};

/// A tile whose 56 upper rows are 4 runs each, and the others the row above, and its rows as they
/// are written; the first row has one run more where `more` says so.
fn tile(more: bool) -> (Vec<u8>, Vec<u8>) {
    let (mut cells, mut rows) = (Vec::new(), Vec::new());
    for row in 0..64 {
        let odd = row % 2;
        let runs: &[(usize, u8)] = match row {
            0 if more => &[(16, 1), (16, 2), (16, 3), (15, 4), (1, 5)],
            56.. => &[],
            _ if odd == 1 => &[(16, 5), (16, 6), (16, 7), (16, 8)],
            _ => &[(16, 1), (16, 2), (16, 3), (16, 4)],
        };
        rows.push(runs.len() as u8);
        for (count, cell) in runs {
            rows.extend([*count as u8, *cell]);
            cells.extend(vec![*cell; *count]);
        }
        if runs.is_empty() {
            cells.extend_from_within(cells.len() - 64..);
        }
    }
    (cells, rows)
}

/// Saved: 512 bytes of rows for each byte of a cell are few enough, and any more are not.
#[test]
fn a_tile_of_just_few_enough_colors_is_saved_as_its_rows() {
    let (cells, rows) = tile(false);
    assert_eq!(rows.len(), 512);
    assert_eq!(pack(&cells, 1).as_ref(), Some(&rows));
    assert_eq!(unpack(&rows, 1), Some(cells));

    let (cells, rows) = tile(true);
    assert_eq!(rows.len(), 514);
    assert_eq!(pack(&cells, 1), None);
    assert_eq!(unpack(&rows, 1), None);
}
