use super::*;

/// Past the middle from the page the eye sees the side the edge faces, before it the bevel alone, and nowhere
/// the glass that goes on past it.
#[test]
fn the_edge_of_a_page_shows_its_side_and_leaves_the_page_alone() {
    let grey = [120, 120, 120, 255];
    for (left, only, side) in [
        (220.0, GlassSide::Left, 3),
        (40.0, GlassSide::Left, 0),
        (34.0, GlassSide::Right, 3),
        (214.0, GlassSide::Right, 0),
    ] {
        let slab = slab(vec![page_edge(left, only)]);
        let drawn = bench().drawn(|_, _| grey, std::slice::from_ref(&slab));
        let changed: Vec<u32> = (0..SIZE.0)
            .filter(|x| at(&drawn, *x, SIZE.1 / 2) != grey)
            .collect();
        let (first, last, seen) = match only {
            GlassSide::Left => (
                left as u32 - side,
                left as u32 + 1,
                left as u32 - side.min(1),
            ),
            GlassSide::Right => (
                left as u32,
                left as u32 + 1 + side,
                left as u32 + 1 + side.min(1),
            ),
        };
        let around = first - 1..=last + 1;
        assert!(!changed.is_empty(), "an edge at {left} shows");
        assert!(
            changed.iter().all(|x| around.contains(x)),
            "an edge at {left} is drawn at {changed:?}"
        );
        assert!(changed.contains(&seen), "{changed:?}");
        // The light changes a little on the way down, but the edge has no bevel at the picture's ends.
        let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 8);
        for (end, inner) in [(0, 3), (SIZE.1 - 1, SIZE.1 - 4)] {
            for x in left as u32..left as u32 + 2 {
                let (end, inner) = (at(&drawn, x, end), at(&drawn, x, inner));
                assert!(
                    near(end, inner),
                    "it ends in the picture: {end:?}, {inner:?}"
                );
            }
        }
        // Nor do rows beside each other differ, as they would where rounding decides what a ray meets.
        for (x, y) in (0..2).flat_map(|x| (1..SIZE.1).map(move |y| (left as u32 + x, y))) {
            let (above, here) = (at(&drawn, x, y - 1), at(&drawn, x, y));
            assert!(near(above, here), "at {x}, {y}: {above:?}, {here:?}");
        }
        let traced: f32 = slab.sees(EYE).iter().map(|part| part.width()).sum();
        assert!(traced <= 6.0, "{traced} points of it are traced");
    }
}
