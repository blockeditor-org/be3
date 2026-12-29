use super::*;

/// The eye before the middle sees the lower side of a bar above it, as far as the bar's back shows
/// under its face. No more than that is drawn anew: not past the side's round corners, and nothing
/// above the bar, whose upper side faces away.
#[test]
fn a_slab_shows_the_sides_that_face_the_middle_with_their_round_corners() {
    let radius = 9.0;
    let mut bar = pane(80.0, 2.0, 96.0, 2.0 * radius, frosted());
    bar.radii = [radius; 4];
    // How far `at` is out of the bar as it shows at a depth of it drawn in by `scale`.
    let away = |at: Pos2, scale: f32| {
        let middle = EYE.size / 2.0;
        let line = bar.rect.expand2(vec2(-radius, 0.0));
        let at = pos2(
            middle.x + (at.x - middle.x) / scale,
            middle.y + (at.y - middle.y) / scale,
        );
        let nearest = pos2(at.x.clamp(line.min.x, line.max.x), line.center().y);
        (at - nearest).length() - radius
    };
    let back = 1.0 / (1.0 + THICKNESS / FOCAL / EYE.size.y);
    let depths = |at: Pos2| {
        let step = |step: i32| away(at, 1.0 + (back - 1.0) * step as f32 / 20.0);
        (0..=20).map(step).fold(f32::MAX, f32::min)
    };
    let drawn = bench().drawn(|_, _| [255; 4], &[slab(vec![bar])]);
    let mut side = 0;
    for (x, y) in (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y))) {
        let middle = pos2(x as f32 + 0.5, y as f32 + 0.5);
        let changed = at(&drawn, x, y) != [255; 4];
        if depths(middle) > 1.0 {
            assert!(!changed, "at {x}, {y}");
        }
        if away(middle, 1.0) > 1.0 && depths(middle) < -0.8 {
            assert!(changed, "at {x}, {y}");
            side += 1;
        }
    }
    assert!(side > 80, "its side shows along all of it: {side} pixels");
}
