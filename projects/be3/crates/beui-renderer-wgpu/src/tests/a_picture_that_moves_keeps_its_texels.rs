use super::*;

/// One drawn for its place, which covers its last column and row in part, wherever that begins:
/// stretched to where each of its edges is nearest, it would be soft in one frame of a drag and
/// sharp in the next.
#[test]
fn a_picture_that_moves_keeps_its_texels() {
    let texels: Vec<[u8; 4]> = (0..24_u32 * 24)
        .map(|at| [(at % 2 * 255) as u8, (at / 24 % 2 * 255) as u8, 0, 255])
        .collect();
    let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    let picture = shown(texture_of(&target, 24, &texels));
    for step in 0..10_u32 {
        let corner = pos2(7.0 + 0.1 * step as f32, 11.0 + 0.3 * step as f32);
        let rect = Rect::from_min_size(corner, vec2(23.4, 23.4));
        target.draw(Color32::TRANSPARENT, Repaint::Everything, |painter| {
            painter.texture(rect, &picture, 0.0);
        });
        let capture = target.read();
        let (left, top) = (corner.x.round() as u32, corner.y.round() as u32);
        let held = |at: &usize| {
            let (x, y) = (*at as u32 % 24, *at as u32 / 24);
            capture.pixel(left + x, top + y) == texels[*at]
        };
        let soft = (0..texels.len()).filter(|at| !held(at)).count();
        assert_eq!(soft, 0, "of {} texels, at {corner:?}", texels.len());
    }
}
