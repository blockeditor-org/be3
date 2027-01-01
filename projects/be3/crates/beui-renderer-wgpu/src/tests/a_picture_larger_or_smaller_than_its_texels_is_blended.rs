use super::*;

#[test]
fn a_picture_larger_or_smaller_than_its_texels_is_blended() {
    let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
    let mut target = Target::in_format(wgpu::TextureFormat::Rgba8Unorm);
    let halves = shown(texture_of(&target, 2, &[red, blue, red, blue]));
    let checks: Vec<_> = (0..32 * 32)
        .map(|at| [red, blue][(at + at / 32) % 2])
        .collect();
    let checks = shown(texture_of(&target, 32, &checks));
    target.draw(Color32::TRANSPARENT, Repaint::Everything, |painter| {
        let at = |x: f32, side: f32| Rect::from_min_size(pos2(x, 8.0), Vec2::splat(side));
        painter.texture(at(4.0, 32.0), &halves, 0.0);
        painter.texture(at(44.0, 16.0), &checks, 0.0);
    });
    let capture = target.read();
    assert_eq!(capture.pixel(6, 24), red, "before its first texel's middle");
    assert_eq!(capture.pixel(33, 24), blue, "past its last one's");
    let between = capture.pixel(20, 24);
    let half = capture.pixel(52, 16);
    for [r, _, b, a] in [between, half] {
        assert!(r.abs_diff(128) <= 10 && b.abs_diff(128) <= 10, "{r}, {b}");
        assert_eq!(a, 255);
    }
}
