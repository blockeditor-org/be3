use super::*;
use beui_types::{Path, Stroke};

/// A stroke's sharp corner reaches far past its line's, and a turned square's past the square.
/// Holes that only those reach are left whole by them, as with the holes on layers.
#[test]
fn a_miter_and_a_turned_corner_go_around_a_hole_only_they_reach() {
    let tip = Rect::from_min_max(pos2(6.0, 4.0), pos2(22.0, 14.0));
    let corner = Rect::from_min_max(pos2(54.0, 30.0), pos2(62.0, 50.0));
    let shown = |radius: Option<f32>| {
        let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
        let layers = layers(|| {
            target.draw_in(
                &context,
                Color32::BLACK,
                |_| Repaint::Everything,
                |painter| {
                    let path = Path::new()
                        .move_to(pos2(10.0, 50.0))
                        .line_to(pos2(14.0, 20.0))
                        .line_to(pos2(18.0, 50.0));
                    let stroke = Stroke::new(3.0).miter_limit(20.0);
                    painter.stroke_path(&path, &stroke, Color32::WHITE);
                    let center = pos2(42.0, 40.0);
                    painter
                        .rotated(center, std::f32::consts::FRAC_PI_4)
                        .rect_filled(
                            Rect::from_center_size(center, vec2(20.0, 20.0)),
                            0.0,
                            Color32::WHITE,
                        );
                    for hole in [tip, corner] {
                        if let Some(radius) = radius {
                            painter.punch(hole, radius);
                        }
                    }
                },
            );
        });
        (target.read(), layers)
    };
    let (whole, _) = shown(None);
    for (x, y) in [(13, 12), (54, 39)] {
        assert_ne!(whole.pixel(x, y), [0, 0, 0, 255], "drawn at ({x}, {y})");
    }
    let (around, none) = shown(Some(0.0));
    let (layered, _) = shown(Some(f32::MIN_POSITIVE));
    assert_eq!(none, 0);
    assert!(around.pixels == layered.pixels);
    for (x, y) in [(13, 12), (54, 39)] {
        assert_eq!(around.pixel(x, y), [0; 4], "a hole at ({x}, {y})");
    }
}
