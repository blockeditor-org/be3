use super::*;
use be_sdk_beui::beui::{Rect, pos2};

/// Lines of writing a few points high, each letter a loop and every third one dotted by a tap.
#[test]
fn handwriting_is_drawn_as_it_was_written_at_full_size() {
    let mut strokes = Vec::new();
    for index in 0..120u128 {
        let (column, row) = ((index % 20) as f32, (index / 20) as f32);
        // Out of what is built as the canvas opens.
        let at = CanvasPoint::new(1_000.0 + column * 9.0, row * 18.0 - 50.0);
        let turn = |step: usize| {
            let along = step as f32 / 16.0 * std::f32::consts::TAU;
            CanvasPoint::new(
                at.x + 2.5 * along.cos() + step as f32 * 0.2,
                at.y + 3.0 * along.sin(),
            )
        };
        let mut letter: Vec<Vec<CanvasPoint>> = vec![(0..=16).map(turn).collect()];
        if index % 3 == 0 {
            letter.push(vec![CanvasPoint::new(at.x + 1.0, at.y - 7.0)]);
        }
        for points in letter {
            let mut stroke = path(Uuid::from_u128(strokes.len() as u128 + 1), &points);
            stroke.shape = CanvasShape::Freehand;
            stroke.pressures = vec![0.5; points.len()];
            stroke.style.stroke_width = 1.6;
            strokes.push(stroke);
        }
    }
    let mut editor = editor(&strokes);
    let size = editor.rect().size();
    let mut see = |scale: f32, x: f32| {
        let center = pos2(size.x / 2.0 - x * scale, size.y / 2.0);
        editor.set_view(Rect::from_center_size(center, size * scale), scale);
        editor.run();
        editor.settle();
        editor.snapshot(&format!(
            "handwriting_is_drawn_as_it_was_written_at_full_size.{scale}"
        ));
        strokes
            .iter()
            .filter(|stroke| editor.shown(&format!("infinite-canvas.entity.{}", stroke.id)))
            .count()
    };
    assert_eq!(see(0.3, 0.0), 0, "each is a pixel or two");
    assert_eq!(see(1.0, 1_090.0), strokes.len(), "each is drawn as itself");
}
