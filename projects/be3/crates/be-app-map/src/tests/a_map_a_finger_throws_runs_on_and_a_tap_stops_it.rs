use super::*;
use be_sdk_beui::beui::TouchPhase;
use std::time::Duration;

#[test]
fn a_map_a_finger_throws_runs_on_and_a_tap_stops_it() {
    let mut editor = phone(Vec2::new(390.0, 844.0));
    serve_tiles(&mut editor);
    editor.settle();
    let from = editor.content_rect().expect("the map is laid out").center();
    let place = |editor: &BeuiTest<MapRoot>| editor.rect_of("map.tile.2.1.1").min;
    let mut at = from;
    editor.fingers(TouchPhase::Start, &[(1, at)]);
    for _ in 0..6 {
        at += Vec2::new(12.0, 6.0);
        editor.advance(Duration::from_millis(16));
        editor.fingers(TouchPhase::Move, &[(1, at)]);
    }
    editor.fingers(TouchPhase::End, &[(1, at)]);
    let released = place(&editor);
    editor.advance(Duration::from_millis(100));
    editor.run();
    let running = place(&editor);
    assert!(running.x > released.x + 5.0, "it runs on");
    editor.fingers(TouchPhase::Start, &[(1, from)]);
    let caught = place(&editor);
    editor.advance(Duration::from_millis(100));
    editor.run();
    editor.fingers(TouchPhase::End, &[(1, from)]);
    editor.settle();
    assert_eq!(place(&editor), caught, "the tap stops it");
}
