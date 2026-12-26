use super::*;

/// Rects of damage that cross, or only touch, each draw what they hold: a see-through shape over
/// both shows as in a whole repaint, with no pixel drawn twice.
#[test]
fn damage_that_overlaps_draws_what_is_see_through_once() {
    let ground = Color32::from_rgb(20, 40, 90);
    let white = |alpha| Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
    let paint = |painter: &Painter| {
        painter.rect_filled(everything(), 0.0, ground);
        painter.rect_filled(everything().shrink(3.0), 0.0, white(90));
        disc(painter, pos2(30.0, 30.0), 24.3, white(120));
    };
    let mut target = Target::new();
    target.draw(ground, Repaint::Everything, paint);
    let whole = target.read();
    let rect = |left, top, width, height| Rect::from_min_size(pos2(left, top), vec2(width, height));
    for (one, other) in [
        (rect(0.0, 28.0, 60.0, 2.0), rect(28.0, 0.0, 2.0, 60.0)),
        (rect(0.0, 10.0, 60.0, 4.0), rect(20.0, 14.0, 4.0, 46.0)),
        // Pixels that both cover in part.
        (rect(0.0, 20.0, 60.0, 4.5), rect(40.5, 24.5, 4.0, 30.0)),
    ] {
        let region = beui_types::geometry::Region::from(one).union(other.into());
        assert_eq!(region.rects().len(), 2, "the rects are kept apart");
        target.draw(
            ground,
            Repaint::Region {
                region,
                background: ground,
            },
            paint,
        );
        assert!(
            target.read().pixels == whole.pixels,
            "{one:?} and {other:?}"
        );
    }
}
