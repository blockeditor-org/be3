use super::*;

/// On a black page it is thinner than a pixel, and nothing about it changes on the way down but the
/// light, wherever between two pixels the page has come to.
#[test]
fn the_line_at_a_pages_edge_has_no_steps_over_black() {
    let black = [0, 0, 0, 255];
    let bench = bench();
    for (step, side) in (0..8).flat_map(|step| [(step, GlassSide::Left), (step, GlassSide::Right)])
    {
        let left = 30.0 + 23.125 * step as f32;
        let mut edge = page_edge(left, side);
        edge.look = GlassLook {
            plate: Some([0, 0, 0]),
            reflects: false,
            ..edge.look
        };
        let drawn = bench.drawn(|_, _| black, &[slab(vec![edge])]);
        let columns = left as u32 - 4..left as u32 + 8;
        for (x, y) in columns.flat_map(|x| (5..SIZE.1 - 4).map(move |y| (x, y))) {
            let (above, here) = (at(&drawn, x, y - 1), at(&drawn, x, y));
            assert!(
                above.iter().zip(here).all(|(a, b)| a.abs_diff(b) <= 8),
                "an edge at {left}, at {x}, {y}: {above:?}, {here:?}"
            );
        }
    }
}
