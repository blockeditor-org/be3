use super::*;

/// A sheet of glass is cut out of what it lies on, which on a surface of its own is nothing, and
/// what it holds is cut out of the sheet again. Neither erases anything there.
#[test]
fn a_punch_over_nothing_takes_no_layer() {
    let sheet = Rect::from_min_max(pos2(4.0, 10.0), pos2(60.0, 60.0));
    let row = Rect::from_min_max(pos2(10.0, 30.0), pos2(50.0, 40.0));
    let shown = |background: Color32, beneath: Option<Rect>| {
        let mut capture = None;
        let taken = layers(|| {
            capture = Some(self::capture(background, |painter| {
                if let Some(beneath) = beneath {
                    painter.rect_filled(beneath, 0.0, Color32::from_rgb(90, 40, 20));
                }
                painter.punch(sheet, 12.0);
                painter.punch(sheet, 12.0);
                painter.rect_filled(row, 0.0, Color32::WHITE);
            }));
        });
        (capture.expect("it is drawn"), taken)
    };
    let (clear, none) = shown(Color32::TRANSPARENT, None);
    assert_eq!(none, 0);
    assert_eq!(clear.pixel(30, 20), [0; 4]);
    assert_eq!(clear.pixel(30, 35), [255; 4]);

    let above = Rect::from_min_max(pos2(0.0, 0.0), pos2(64.0, 8.0));
    assert_eq!(shown(Color32::TRANSPARENT, Some(above)).1, 0, "beside it");
    let (cut, both) = shown(Color32::TRANSPARENT, Some(everything()));
    assert_eq!(both, 1, "what lies beneath is erased, once");
    assert_eq!(cut.pixel(30, 20), [0; 4]);
    assert_eq!(cut.pixel(2, 20), [90, 40, 20, 255]);
    let (cut, both) = shown(Color32::from_rgb(90, 40, 20), None);
    assert_eq!(both, 2, "and so is the background");
    assert_eq!(cut.pixel(30, 20), [0; 4]);
}
