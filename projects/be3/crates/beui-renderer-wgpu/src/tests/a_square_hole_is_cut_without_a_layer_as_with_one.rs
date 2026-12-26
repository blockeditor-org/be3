use super::*;

/// A hole with square corners takes no layer: what lies before it is clipped
/// around it. It shows the same pixels as one cut on a layer, which a radius too small to see
/// asks for: through see-through shapes, beside another hole, and under what follows it.
#[test]
fn a_square_hole_is_cut_without_a_layer_as_with_one() {
    let hole = Rect::from_min_max(pos2(16.0, 12.0), pos2(48.0, 40.0));
    let white = |alpha| Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
    let paint = |painter: &Painter, radius: f32| {
        painter.rect_filled(everything(), 0.0, Color32::from_rgb(20, 40, 90));
        disc(painter, pos2(20.5, 20.3), 14.0, white(120));
        painter.punch(hole, radius);
        painter.rect_filled(
            Rect::from_min_max(pos2(0.0, 44.0), pos2(30.0, 60.0)),
            0.0,
            Color32::from_rgb(10, 120, 60),
        );
        disc(painter, pos2(44.0, 38.0), 9.5, white(70));
        painter.punch(
            Rect::from_min_max(pos2(40.0, 30.0), pos2(64.0, 44.0)),
            radius,
        );
        disc(
            painter,
            pos2(47.0, 33.0),
            6.5,
            Color32::from_rgb(200, 90, 10),
        );
    };
    let shown = |background: Color32, radius: f32| {
        let mut pixels = Vec::new();
        let layers = layers(|| {
            pixels = capture(background, |painter| paint(painter, radius)).pixels;
        });
        (pixels, layers)
    };
    for background in [Color32::TRANSPARENT, Color32::from_rgb(90, 10, 10)] {
        let (cut, none) = shown(background, 0.0);
        let (erased, both) = shown(background, f32::MIN_POSITIVE);
        assert_eq!((none, both), (0, 2), "the layers each takes");
        assert!(cut == erased, "both show the same pixels");
    }
}
