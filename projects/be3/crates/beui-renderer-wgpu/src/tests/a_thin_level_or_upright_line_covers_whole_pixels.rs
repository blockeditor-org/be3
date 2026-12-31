use super::*;

use beui_types::{LineCap, Path, Stroke};

#[test]
fn a_thin_level_or_upright_line_covers_whole_pixels() {
    let white = [255, 255, 255, 255];
    let black = [0, 0, 0, 255];
    let drawn = |path: Path, stroke: Stroke| {
        capture(Color32::BLACK, move |painter| {
            painter.stroke_path(&path, &stroke, Color32::WHITE);
        })
    };
    let thin = Stroke::new(1.0).cap(LineCap::Round);

    let corner = Path::polyline([pos2(8.0, 20.0), pos2(40.0, 20.0), pos2(40.0, 50.0)]);
    let corner = drawn(corner, thin.clone());
    for (x, y) in [(20, 20), (40, 30)] {
        assert_eq!(corner.pixel(x, y), white, "at {x}, {y}");
    }
    for (x, y) in [(20, 19), (20, 21), (39, 30), (41, 30)] {
        assert_eq!(corner.pixel(x, y), black, "at {x}, {y}");
    }

    // Wherever it lies, and as wide as pixels go.
    let between = Path::polyline([pos2(8.0, 20.3), pos2(56.0, 20.3)]);
    let between = drawn(between, Stroke::new(2.4));
    let rows = (17..24).map(|y| between.pixel(30, y)).collect::<Vec<_>>();
    assert_eq!(rows, [black, black, white, white, black, black, black]);

    // One that leans is drawn where it is.
    let leaning = Path::polyline([pos2(8.0, 20.0), pos2(56.0, 21.0)]);
    let leaning = drawn(leaning, thin);
    let [red, ..] = leaning.pixel(10, 20);
    assert!((1..255).contains(&red), "{red}");
}
