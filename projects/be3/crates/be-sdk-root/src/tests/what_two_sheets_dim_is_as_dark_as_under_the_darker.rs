use super::*;

/// A sheet that takes another's place opens while that still stands: the page under both is as
/// dark in that frame as in the one before and after.
#[test]
fn what_two_sheets_dim_is_as_dark_as_under_the_darker() {
    let display = Rect::from_min_max(pos2(0.0, 0.0), pos2(390.0, 800.0));
    let filled = |lower: u8, upper: u8, upper_rect: Rect| {
        let black = |alpha| [0, 0, 0, alpha];
        let mut layers = [
            Layer::filled(LayerId(1), display, black(lower)),
            Layer::filled(LayerId(2), upper_rect, black(upper)),
        ];
        let colors = [(LayerId(1), black(lower)), (LayerId(2), black(upper))];
        fill_scrims(&mut layers, &colors.into_iter().collect());
        layers.map(|layer| layer.fill.expect("a scrim's colour")[3])
    };
    assert_eq!(
        filled(150, 150, display),
        [0, 150],
        "one stands for the other"
    );
    assert_eq!(filled(150, 0, display), [150, 0], "the upper not in yet");
    let [lower, upper] = filled(150, 60, display).map(|alpha| 1.0 - f32::from(alpha) / 255.0);
    let light = (1.0 - lower * upper) * 255.0;
    assert!((light - 150.0).abs() < 1.0, "{light} on its way in");
    let part = Rect::from_min_max(pos2(0.0, 400.0), display.max);
    assert_eq!(
        filled(150, 60, part),
        [150, 60],
        "it covers only some of it"
    );
}
