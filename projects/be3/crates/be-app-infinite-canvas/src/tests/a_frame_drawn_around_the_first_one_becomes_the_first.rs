use super::*;

/// The first slide, and what a preview shows.
#[test]
fn a_frame_drawn_around_the_first_one_becomes_the_first() {
    let first = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(100.0, 80.0),
    );
    let mark = slab(1, CanvasPoint::new(160.0, 0.0));
    let second = frame(
        10,
        CanvasPoint::new(160.0, 0.0),
        CanvasPoint::new(100.0, 80.0),
    );
    let mut editor = vector_editor(&[first.clone(), second.clone(), mark.clone()]);
    let at = on_screen(&editor, &mark);
    editor.click("infinite-canvas.dock.tool.Frame");
    editor.drag(at(-140.0, -100.0), at(40.0, 100.0));
    let frames: Vec<Uuid> = (entities(&editor).iter())
        .filter(|held| held.is_frame())
        .map(|held| held.id)
        .collect();
    let [around, was_first, last] = frames[..] else {
        panic!("three frames");
    };
    assert_eq!([was_first, last], [first.id, second.id]);
    assert_eq!(holders(&editor, [first.id]), [Some(around)]);
}
