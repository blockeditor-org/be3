use super::*;

#[test]
fn a_repainted_region_of_a_see_through_window_is_cleared_first() {
    let left = Rect::from_min_max(pos2(4.0, 4.0), pos2(28.0, 28.0));
    let right = Rect::from_min_max(pos2(36.0, 36.0), pos2(60.0, 60.0));
    for background in [
        Color32::TRANSPARENT,
        Color32::from_rgba_unmultiplied(0, 0, 255, 128),
    ] {
        let mut target = Target::new();
        target.draw(background, Repaint::Everything, |painter| {
            painter.rect_filled(left, 0.0, Color32::WHITE);
            painter.rect_filled(right, 0.0, Color32::WHITE);
        });
        let region = right.into();
        target.draw(
            background,
            Repaint::Region { region, background },
            |painter| painter.rect_filled(left, 0.0, Color32::WHITE),
        );
        let capture = target.read();
        assert_eq!(capture.pixel(16, 16), [255; 4], "outside the region");
        assert_eq!(
            capture.pixel(48, 48),
            capture.pixel(32, 32),
            "the region shows the background alone, laid once"
        );
    }
}
