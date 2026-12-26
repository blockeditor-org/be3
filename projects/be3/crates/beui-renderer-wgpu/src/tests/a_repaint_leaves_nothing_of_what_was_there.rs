use super::*;

/// Where the damage is covered by one opaque colour nothing is cleared before it: what was there
/// shows neither beside a hole nor in it, nor at a rounded one's edge.
#[test]
fn a_repaint_leaves_nothing_of_what_was_there() {
    let ground = Color32::from_rgb(20, 40, 90);
    let hole = Rect::from_min_max(pos2(16.0, 12.0), pos2(48.0, 40.0));
    for (radius, background) in [
        (0.0, ground),
        (9.0, ground),
        (0.0, Color32::TRANSPARENT),
        (9.0, Color32::TRANSPARENT),
    ] {
        let paint = |painter: &Painter| {
            painter.rect_filled(
                Rect::from_min_max(pos2(4.0, 4.0), pos2(30.0, 60.0)),
                0.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 90),
            );
            painter.punch(hole, radius);
        };
        let everywhere = Repaint::Region {
            region: everything().into(),
            background,
        };
        let mut fresh = Target::new();
        fresh.draw(Color32::TRANSPARENT, everywhere, paint);
        let mut target = Target::new();
        target.draw(Color32::WHITE, Repaint::Everything, |painter| {
            painter.rect_filled(everything(), 0.0, Color32::WHITE);
        });
        target.draw(Color32::TRANSPARENT, everywhere, paint);
        let shown = target.read();
        assert!(
            shown.pixels == fresh.read().pixels,
            "radius {radius}, {background:?}"
        );
        assert_eq!(shown.pixel(40, 30), [0; 4], "the hole");
    }
}
