use super::*;

/// The eye sees the lower side of a slab over the middle of the picture, which would show past the
/// slab's round corners, cut straight where the rectangle around it ends.
#[test]
fn a_slab_ends_at_its_rounded_outline_wherever_the_eye_sees_it_from() {
    let radius = 24.0;
    let mut bar = pane(88.0, 0.0, 80.0, 2.0 * radius, frosted());
    bar.radii = [radius; 4];
    let drawn = bench().drawn(halves, &[slab(vec![bar])]);
    let line = bar.rect.expand2(vec2(-radius, 0.0));
    for (x, y) in (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y))) {
        let middle = pos2(x as f32 + 0.5, y as f32 + 0.5);
        let across = middle.x.clamp(line.min.x, line.max.x);
        let away = (middle - pos2(across, line.center().y)).length();
        if away > radius + 1.0 {
            assert_eq!(at(&drawn, x, y), halves(x, y), "at {x}, {y}");
        }
    }
    assert_ne!(at(&drawn, 140, 24), halves(140, 24), "it is drawn");
}
