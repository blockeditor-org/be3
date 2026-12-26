use super::*;

/// One drawing over many holes to come, whose remains are more than are drawn one by one, shows
/// as it does with the holes on layers, and is clipped to one path.
#[test]
fn what_lies_around_many_holes_is_clipped_to_one_path() {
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
                    let white = Color32::from_rgba_unmultiplied(255, 255, 255, 120);
                    disc(painter, pos2(32.0, 32.0), 27.4, white);
                    for at in 0..9 {
                        let (column, row) = ((at % 3) as f32, (at / 3) as f32);
                        let corner = pos2(6.0 + 20.0 * column, 5.0 + 19.0 * row);
                        painter.punch(Rect::from_min_size(corner, vec2(11.0, 8.0)), radius);
                    }
                },
            );
        });
        (target.read(), clips)
    };
    let (around, clips) = shown(0.0);
    let (layered, none) = shown(f32::MIN_POSITIVE);
    assert!(around.pixels == layered.pixels);
    assert_eq!((clips, none), (1, 0));
    assert_eq!(around.pixel(10, 8), [0; 4], "a hole");
}
