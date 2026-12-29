use super::*;

/// Right of the middle the eye sees the side the edge faces, left of it the bevel alone, and nowhere
/// the glass that goes on past it.
#[test]
fn the_edge_of_a_page_shows_its_side_and_leaves_the_page_alone() {
    let grey = [120, 120, 120, 255];
    for (left, side) in [(220.0, 3), (40.0, 0)] {
        let slab = slab(vec![page_edge(left)]);
        let drawn = bench().drawn(|_, _| grey, std::slice::from_ref(&slab));
        let changed: Vec<u32> = (0..SIZE.0)
            .filter(|x| at(&drawn, *x, SIZE.1 / 2) != grey)
            .collect();
        let (first, last) = (left as u32 - side, left as u32 + 1);
        let around = first.saturating_sub(1)..=last;
        assert!(!changed.is_empty(), "an edge at {left} shows");
        assert!(
            changed.iter().all(|x| around.contains(x)),
            "an edge at {left} is drawn at {changed:?}"
        );
        assert!(changed.contains(&(left as u32 - side.min(1))), "{changed:?}");
        for y in [0, SIZE.1 - 1] {
            assert_eq!(
                at(&drawn, left as u32, y),
                at(&drawn, left as u32, SIZE.1 / 2),
                "it goes on past the picture"
            );
        }
        let traced: f32 = slab.sees(EYE).iter().map(|part| part.width()).sum();
        assert!(traced <= 6.0, "{traced} points of it are traced");
    }
}
