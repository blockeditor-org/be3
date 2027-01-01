use super::*;

#[test]
fn a_textures_corners_are_round_by_its_radius() {
    let mut target = Target::new();
    let red = [255, 0, 0, 255];
    let picture = shown(texture_of(&target, 2, &[red; 4]));
    let rect = Rect::from_min_max(pos2(8.0, 8.0), pos2(56.0, 56.0));
    target.draw(Color32::TRANSPARENT, Repaint::Everything, |painter| {
        painter.texture(rect, &picture, 12.0);
    });
    let capture = target.read();
    assert_eq!(capture.pixel(32, 8), red, "its edges stay");
    assert_eq!(capture.pixel(9, 9), [0, 0, 0, 0], "its corners are cut off");
}
