use super::*;

/// The bar is round and see-through, and only where it was and where it is gets repainted: the
/// picture shows again where the bar and its hole left, and is cleared where the hole came to.
#[test]
fn a_bar_with_a_hole_moving_over_a_picture_is_the_frame_drawn_whole() {
    let texels: Vec<[u8; 4]> = (0..48_u32 * 48)
        .map(|at| [(at * 5 % 256) as u8, (at / 48 * 5) as u8, 90, 255])
        .collect();
    let bar = |top: f32| Rect::from_min_size(pos2(4.0, top), vec2(56.0, 20.0));
    let paint = |painter: &Painter, picture: &beui_core::pictured::TextureImage, top: f32| {
        let place = Rect::from_min_size(pos2(8.0, 8.0), vec2(48.0, 48.0));
        painter.texture(place, picture, 0.0);
        painter.rect_filled(
            bar(top),
            8.0,
            Color32::from_rgba_unmultiplied(20, 40, 90, 150),
        );
        painter.punch(bar(top).shrink(6.0), 4.0);
    };
    let (mut target, mut whole) = (Target::new(), Target::new());
    let picture = shown(texture_of(&target, 48, &texels));
    let again = shown(texture_of(&whole, 48, &texels));
    let mut was = None;
    for top in [6.0, 14.0, 40.0] {
        let repaint = was.map_or(Repaint::Everything, |was: Rect| Repaint::Region {
            region: beui_types::geometry::Region::from(was).union(bar(top).into()),
            background: Color32::TRANSPARENT,
        });
        target.draw(Color32::TRANSPARENT, repaint, |painter| {
            paint(painter, &picture, top)
        });
        whole.draw(Color32::TRANSPARENT, Repaint::Everything, |painter| {
            paint(painter, &again, top)
        });
        let drawn = target.read();
        assert!(drawn.pixels == whole.read().pixels, "with the bar at {top}");
        assert_eq!(drawn.pixel(32, top as u32 + 10), [0; 4], "its hole");
        was = Some(bar(top));
    }
}
