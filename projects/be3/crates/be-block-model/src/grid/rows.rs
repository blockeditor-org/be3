//! How a tile with few colors is written: as `rows`, bytes that say what each of its rows is.
//!
//! The rows are written from the top one down, without anything between or around them. A row
//! whose cells are all those of the row above it (blank ones, above the top row) is the byte 0. Any
//! other is the number of its runs, in one byte, then each run from the left: how many cells it has,
//! in one byte, and the bytes of the cell they all are. A run has at least one cell, those of a row
//! come to `TILE` together, and two runs beside each other have different cells.
//!
//! So there is one way to write a tile, and `unpack` reads no other. A tile is written so where its
//! rows take at most an eighth of the bytes its cells do, and cell by cell otherwise.

use super::{TILE, blank_tile, is_blank};

/// The most bytes the rows of a tile whose cells take `size` bytes each come to.
const fn most(size: usize) -> usize {
    TILE * TILE * size / 8
}

/// The rows of a tile of `cells` of `size` bytes each, or none where they take too many bytes,
/// which it finds out without reading the tile any further.
pub(crate) fn pack(cells: &[u8], size: u8) -> Option<Vec<u8>> {
    let size = usize::from(size);
    let blank = [0; TILE * u8::MAX as usize];
    let mut above = &blank[..TILE * size];
    let mut rows = Vec::new();
    for row in cells.chunks_exact(TILE * size) {
        let runs = rows.len();
        rows.push(0);
        if row != above {
            let mut rest = row;
            while !rest.is_empty() {
                let cell = &rest[..size];
                let run = rest.chunks_exact(size).take_while(|next| *next == cell);
                let count = run.count();
                rows[runs] += 1;
                rows.push(count as u8);
                rows.extend_from_slice(cell);
                rest = &rest[count * size..];
                if rows.len() > most(size) {
                    return None;
                }
            }
        }
        if rows.len() > most(size) {
            return None;
        }
        above = row;
    }
    Some(rows)
}

/// The cells of the tile that `pack` writes as `rows`, none for one it writes no tile as.
pub(crate) fn unpack(rows: &[u8], size: u8) -> Option<Vec<u8>> {
    let width = usize::from(size);
    if rows.len() > most(width) {
        return None;
    }
    let mut cells = blank_tile(size);
    let mut rest = rows;
    for row in 0..TILE {
        let start = row * TILE * width;
        let end = start + TILE * width;
        let runs = *rest.split_off_first()?;
        if runs == 0 {
            if row > 0 {
                cells.copy_within(start - TILE * width..start, start);
            }
            continue;
        }
        let mut at = start;
        for _ in 0..runs {
            let count = usize::from(*rest.split_off_first()?);
            let cell = rest.split_off(..width)?;
            let run = cells[at..end].get_mut(..count * width)?;
            run.chunks_exact_mut(width)
                .for_each(|to| to.copy_from_slice(cell));
            at += count * width;
        }
        if at != end {
            return None;
        }
    }
    // Written any other way than `pack` does, one tile would have two forms.
    let whole = rest.is_empty() && !is_blank(&cells);
    (whole && pack(&cells, size).as_deref() == Some(rows)).then_some(cells)
}
