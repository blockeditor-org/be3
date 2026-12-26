//! Bytes too many for one call: the canonical ABI's lists end at 256 MiB, which a buffer as large as
//! WebGPU allows by default passes.

use std::ops::Range;

/// The most bytes one call passes: under a list's longest, and a place a mapped range may start.
pub(crate) const MOST: u64 = (1 << 28) - 8;

/// `length` split into ranges of at most `most`, or one empty range.
pub(crate) fn pieces(length: u64, most: u64) -> impl Iterator<Item = Range<u64>> {
    (0..length.div_ceil(most).max(1)).map(move |piece| {
        let start = piece * most;
        start..(start + most).min(length)
    })
}

/// Part of a texture write: which of its rows, in texels from its origin, of which layer, and the
/// data of it.
#[derive(Debug, PartialEq)]
pub(crate) struct Rows {
    pub(crate) rows: Range<u32>,
    pub(crate) layer: u32,
    pub(crate) data: Range<usize>,
}

/// A write of `size` of a texture whose blocks are `block` rows high, from `length` bytes in
/// `layout`, split into writes of rows of one layer with at most `most` bytes, or as many as a row
/// of blocks takes. None if it names no bytes in a row, so is one.
pub(crate) fn texture_pieces(
    layout: wgpu::TexelCopyBufferLayout,
    size: wgpu::Extent3d,
    block: u32,
    length: usize,
    most: u64,
) -> Option<impl Iterator<Item = Rows>> {
    let row = u64::from(layout.bytes_per_row.filter(|row| *row > 0)?);
    let high = u64::from(size.height.div_ceil(block));
    let layer = layout.rows_per_image.map_or(high, u64::from) * row;
    let at = move |bytes: u64| (bytes.min(length as u64)) as usize;
    Some((0..size.depth_or_array_layers).flat_map(move |index| {
        let start = layout.offset + u64::from(index) * layer;
        pieces(high, (most / row).max(1)).map(move |blocks| Rows {
            rows: blocks.start as u32 * block..(blocks.end as u32 * block).min(size.height),
            layer: index,
            data: at(start + blocks.start * row)..at(start + blocks.end * row),
        })
    }))
}
