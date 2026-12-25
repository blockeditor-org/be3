use super::*;
use be_sdk_beui::beui::{Rect, pos2};

/// E-paper takes a while to draw each frame, and shows every one of them.
#[test]
fn without_motion_a_zoom_builds_in_one_frame_when_it_rests() {
    let shapes: Vec<CanvasEntity> = (0..450)
        .map(|index| {
            let at = CanvasPoint::new(
                (index % 30) as f32 * 300.0 - 4_350.0,
                (index / 30) as f32 * 300.0 - 2_100.0,
            );
            placed(index + 1, CanvasShape::Rectangle, at)
        })
        .collect();
    let mut editor = editor(&shapes);
    editor.set_preferences(be_sdk_beui::Preferences {
        motion: be_sdk_beui::Motion::Instant,
        ..Default::default()
    });
    editor.run();
    let size = editor.rect().size();
    let mut held = Vec::new();
    for scale in [0.3, 0.2, 0.1] {
        let center = pos2(size.x / 2.0, size.y / 2.0);
        editor.set_view(Rect::from_center_size(center, size * scale), scale);
        editor.step(Vec::new());
        held.push(editor.document().performance().latest().nodes);
    }
    for _ in 0..40 {
        editor.step(Vec::new());
        held.push(editor.document().performance().latest().nodes);
    }
    held.dedup();
    let (last, during) = held.split_last().expect("frames ran");
    assert!(
        during.iter().all(|nodes| nodes + 300 < *last),
        "all in the last: {held:?}"
    );
}
