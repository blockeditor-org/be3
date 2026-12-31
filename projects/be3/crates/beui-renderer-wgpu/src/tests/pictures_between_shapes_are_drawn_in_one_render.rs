use super::*;

#[test]
fn pictures_between_shapes_are_drawn_in_one_render() {
    let mut target = Target::new();
    let (red, blue) = ([255, 0, 0, 255], Color32::from_rgb(0, 0, 255));
    let pictures: Vec<_> = (0..50)
        .map(|_| shown(texture_of(&target, 2, &[red; 4])))
        .collect();
    let at = |index: usize| Rect::from_min_size(pos2(index as f32, 8.0), vec2(8.0, 8.0));
    for count in [1, 50] {
        target.draw(Color32::TRANSPARENT, Repaint::Everything, |painter| {
            for (index, picture) in pictures[..count].iter().enumerate() {
                painter.texture(at(index), picture, 0.0);
                painter.rect_filled(at(index).translate(vec2(4.0, 0.0)), 0.0, blue);
            }
        });
        let rendered = target.renderer.vello.as_ref().map(|vello| vello.rendered);
        assert_eq!(rendered, Some(1), "with {count} pictures");
        let capture = target.read();
        assert_eq!(capture.pixel(1, 12), red);
        assert_eq!(capture.pixel(count as u32 + 9, 12), blue.to_array());
    }
}
