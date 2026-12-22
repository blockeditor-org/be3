use super::*;

#[test]
fn a_transfer_longer_than_a_call_passes_goes_in_pieces() {
    let split = |length| pieces(length, 16).collect::<Vec<_>>();
    assert_eq!(split(40), [0..16, 16..32, 32..40]);
    assert_eq!(split(16), [0..16]);
    // Nothing to write is still a call, which the host may refuse.
    assert_eq!(split(0), [0..0]);

    // Two layers of 10 rows of texels in 4-row blocks, whose last row of blocks and of data is
    // short, with a row of blocks between the layers.
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 4,
        bytes_per_row: Some(8),
        rows_per_image: Some(4),
    };
    let size = wgpu::Extent3d {
        width: 4,
        height: 10,
        depth_or_array_layers: 2,
    };
    let rows = |rows, layer, data| Rows { rows, layer, data };
    let split: Vec<Rows> = texture_pieces(layout, size, 4, 58, 16).unwrap().collect();
    assert_eq!(
        split,
        [
            rows(0..8, 0, 4..20),
            rows(8..10, 0, 20..28),
            rows(0..8, 1, 36..52),
            rows(8..10, 1, 52..58),
        ]
    );
}
