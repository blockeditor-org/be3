use super::*;

/// Translucent ones too: they are premultiplied, as what a surface holds is.
#[test]
fn a_picture_shown_at_its_size_is_its_texels() {
    let texels: Vec<[u8; 4]> = (0..24_u32 * 24)
        .map(|at| {
            let alpha = (at * 37 % 256) as u8;
            let part = |step: u32| (at * step % (u32::from(alpha) + 1)) as u8;
            [part(91), part(57), part(23), alpha]
        })
        .collect();
    let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    let picture = shown(texture_of(&target, 24, &texels));
    let rect = Rect::from_min_size(pos2(7.0, 11.0), vec2(24.0, 24.0));
    target.draw(Color32::TRANSPARENT, Repaint::Everything, |painter| {
        painter.texture(rect, &picture, 0.0);
    });
    let capture = target.read();
    for (at, texel) in texels.iter().enumerate() {
        let (x, y) = (at as u32 % 24, at as u32 / 24);
        assert_eq!(capture.pixel(7 + x, 11 + y), *texel, "at {x},{y}");
    }
}
