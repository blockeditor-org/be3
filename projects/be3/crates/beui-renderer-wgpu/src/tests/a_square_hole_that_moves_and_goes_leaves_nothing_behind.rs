use super::*;

/// A hole that moves, and then goes, repainting only where it was and where it is: the place it
/// left is painted again, the place it came to is cleared, and nothing takes a layer.
#[test]
fn a_square_hole_that_moves_and_goes_leaves_nothing_behind() {
    let at = |left: f32| Rect::from_min_size(pos2(left, 16.0), vec2(20.0, 24.0));
    let white = |alpha| Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
    let paint = |painter: &Painter, hole: Option<Rect>| {
        painter.rect_filled(everything(), 0.0, Color32::from_rgb(20, 40, 90));
        disc(painter, pos2(30.0, 30.0), 18.0, white(120));
        if let Some(hole) = hole {
            painter.punch(hole, 0.0);
        }
    };
    let mut target = Target::new();
    let mut was = None;
    let layers = layers(|| {
        for hole in [None, Some(at(8.0)), Some(at(18.0)), Some(at(40.0)), None] {
            let mut region = beui_types::geometry::Region::NOTHING;
            for rect in was.into_iter().chain(hole) {
                region.add(rect);
            }
            let repaint = match was.is_none() && hole.is_none() {
                true => Repaint::Everything,
                false => Repaint::Region {
                    region,
                    background: Color32::TRANSPARENT,
                },
            };
            target.draw(Color32::TRANSPARENT, repaint, |painter| {
                paint(painter, hole)
            });
            let whole = capture(Color32::TRANSPARENT, |painter| paint(painter, hole));
            let shown = target.read();
            assert!(shown.pixels == whole.pixels, "with the hole at {hole:?}");
            if let Some(hole) = hole {
                let center = hole.center();
                assert_eq!(shown.pixel(center.x as u32, center.y as u32), [0; 4]);
            }
            was = hole;
        }
    });
    assert_eq!(layers, 0);
}
