use super::*;

#[test]
fn frost_read_at_once_is_as_it_is_ray_by_ray() {
    let bench = bench();
    // Frost that differs from another pane's of its slab by a hair is none its slab has read.
    let other = GlassLook {
        frost: hoary().frost + 0.001,
        ..hoary()
    };
    let drawn = |beside| {
        let glass = pane(60.0, 20.0, 190.0, 150.0, hoary());
        let beside = pane(4.0, 4.0, 20.0, 20.0, beside);
        bench.drawn(halves, &[slab(vec![glass, beside])])
    };
    let (once, rays) = (drawn(hoary()), drawn(other));
    let apart = (100..240).flat_map(|x| (40..150).map(move |y| (x, y)));
    let most = apart.map(|(x, y)| at(&once, x, y)[1].abs_diff(at(&rays, x, y)[1]));
    let most = most.max();
    assert!(most > Some(0) && most < Some(8), "{most:?}");
}
