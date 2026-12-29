use super::*;

/// The piece at the end of a bar with round ends is narrower than the bar is high.
#[test]
fn the_narrow_end_of_a_round_bar_has_the_bars_curve() {
    let radius = 24.0;
    let grey = [120, 120, 120, 255];
    // In the middle, where the eye sees none of its sides.
    let mut end = pane(107.0, 72.0, 42.0, 2.0 * radius, plate());
    end.radii = [10_000.0, 0.0, 0.0, 10_000.0];
    let drawn = bench().drawn(|_, _| grey, &[slab(vec![end])]);
    let middle = end.rect.min + vec2(radius, radius);
    for (x, y) in (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y))) {
        let point = pos2(x as f32 + 0.5, y as f32 + 0.5);
        if !end.rect.contains(point) {
            continue;
        }
        let out = match point.x < middle.x {
            true => (point - middle).length() - radius,
            false => -radius,
        };
        let changed = at(&drawn, x, y) != grey;
        assert!(changed || out > -1.0, "{x}, {y} is in it");
        assert!(!changed || out < 1.0, "{x}, {y} is out of it");
    }
}
