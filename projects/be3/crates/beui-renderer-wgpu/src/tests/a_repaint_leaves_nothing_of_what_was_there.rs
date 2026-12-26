use super::*;

/// Where one opaque colour covers the damage nothing is cleared before it: what was there shows
/// neither beside a hole nor in it, nor at a rounded one's edge. Where the colour misses some of
/// the damage, all that was there is gone too.
#[test]
fn a_repaint_leaves_nothing_of_what_was_there() {
    let ground = Color32::from_rgb(20, 40, 90);
    let hole = Rect::from_min_max(pos2(16.0, 12.0), pos2(48.0, 40.0));
    let most = Rect::from_min_max(pos2(0.0, 0.0), pos2(64.0, 52.0));
    for (background, covered, below) in [
        (ground, None, ground),
        (Color32::TRANSPARENT, None, Color32::TRANSPARENT),
        (Color32::TRANSPARENT, Some(everything()), ground),
        (Color32::TRANSPARENT, Some(most), Color32::TRANSPARENT),
    ] {
        for radius in [0.0, 9.0] {
            let paint = |painter: &Painter| {
                if let Some(covered) = covered {
                    painter.rect_filled(covered, 0.0, ground);
                }
                painter.rect_filled(
                    Rect::from_min_max(pos2(4.0, 4.0), pos2(30.0, 50.0)),
                    0.0,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 90),
                );
                painter.punch(hole, radius);
            };
            let everywhere = Repaint::Region {
                region: everything().into(),
                background,
            };
            let mut fresh = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
            fresh.draw(Color32::TRANSPARENT, everywhere, paint);
            let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
            target.draw(Color32::WHITE, Repaint::Everything, |painter| {
                painter.rect_filled(everything(), 0.0, Color32::WHITE);
            });
            target.draw(Color32::TRANSPARENT, everywhere, paint);
            let shown = target.read();
            let case = format!("radius {radius}, {background:?}, {covered:?}");
            assert!(shown.pixels == fresh.read().pixels, "{case}");
            assert_eq!(shown.pixel(40, 30), [0; 4], "the hole: {case}");
            assert_eq!(shown.pixel(32, 58), below.to_array(), "below: {case}");
        }
    }
}
