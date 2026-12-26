use super::*;
use beui_types::{FillRule, Path, Stroke};

/// Drawings and holes by turns, as on a canvas of blocks: each drawing goes around only the holes
/// that reach it, so however many there are none is clipped to a path, and the lot shows as it does
/// with the holes on layers.
#[test]
fn many_drawings_among_many_holes_clip_to_no_path() {
    let shown = |radius: f32| {
        let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
        let clips = path_clips(|| {
            target.draw_in(
                &context,
                Color32::TRANSPARENT,
                |_| Repaint::Everything,
                |painter| {
                    painter.rect_filled(everything(), 0.0, Color32::from_rgb(20, 40, 90));
                    for at in 0..225_u16 {
                        let (column, row) = (f32::from(at % 15), f32::from(at / 15));
                        let corner = pos2(2.0 + 4.0 * column, 2.0 + 4.0 * row);
                        let color = Color32::from_rgb(200, 90, 10);
                        let [from, to] = [corner, corner + vec2(3.0, 2.5)];
                        let path = Path::new()
                            .move_to(from)
                            .line_to(pos2(to.x, from.y))
                            .line_to(to);
                        match at % 3 {
                            0 => painter.fill_path(&path, FillRule::NonZero, color),
                            1 => painter.stroke_path(&path, &Stroke::new(0.5), color),
                            _ => painter.line(from, to, 0.5, color),
                        }
                        painter.punch(Rect::from_min_size(corner, vec2(2.0, 2.0)), radius);
                    }
                },
            );
        });
        (target.read(), clips)
    };
    let (around, clips) = shown(0.0);
    let (layered, _) = shown(f32::MIN_POSITIVE);
    // The ground, drawn before every hole, is.
    assert_eq!(clips, 1);
    let most = around.pixels.iter().zip(&layered.pixels);
    let most = most.map(|(one, other)| one.abs_diff(*other)).max();
    assert!(most <= Some(1), "{most:?}");
}
