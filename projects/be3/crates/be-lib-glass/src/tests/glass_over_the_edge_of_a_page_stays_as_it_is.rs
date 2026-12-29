use super::*;

/// A page that slides under a bar is no higher than one at rest, so nothing of the bar moves but
/// what the edge shows of itself through it.
#[test]
fn glass_over_the_edge_of_a_page_stays_as_it_is() {
    for look in [GlassLook::CLEAR, frosted(), hoary()] {
        let look = GlassLook {
            hang: GlassHang::Page(0.5),
            ..look
        };
        let bar = slab(vec![pane(4.0, 10.0, 248.0, 40.0, look)]);
        let alone = bench().drawn(halves, std::slice::from_ref(&bar));
        let over = bench().drawn(
            halves,
            &[slab(vec![page_edge(240.0, GlassSide::Left)]), bar],
        );
        let far = (240.0 - REACH) as u32 - 8;
        for (x, y) in (0..SIZE.1).flat_map(|y| (0..far).map(move |x| (x, y))) {
            assert_eq!(at(&over, x, y), at(&alone, x, y), "at {x}, {y}");
        }
    }
}
