use super::*;
use be_sdk_beui::beui::{Key, Modifiers};

/// The pointer says what goes into a frame: where the press began for what is drawn, where it ends
/// for what is dropped. A frame takes along what it holds.
#[test]
fn a_frame_holds_what_is_drawn_or_dropped_on_it_and_takes_it_along() {
    let frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let mark = slab(1, CanvasPoint::new(160.0, 0.0));
    let mut editor = vector_editor(&[frame.clone(), mark.clone()]);
    let at = on_screen(&editor, &mark);

    editor.key(Key::R, Modifiers::NONE);
    editor.drag(at(-140.0, -80.0), at(-100.0, -50.0));
    editor.key(Key::R, Modifiers::NONE);
    editor.drag(at(20.0, 80.0), at(70.0, 130.0));
    editor.key(Key::R, Modifiers::NONE);
    editor.drag(at(70.0, -130.0), at(20.0, -80.0));
    let [.., outside] = &entities(&editor)[..] else {
        panic!("three rectangles");
    };
    let outside = outside.id;
    let drawn: Vec<Uuid> = (entities(&editor).iter())
        .filter(|held| held.holder() == Some(frame.id))
        .map(|held| held.id)
        .collect();
    assert_eq!(drawn.len(), 2, "the two pressed on it");
    assert_eq!(holders(&editor, [outside, mark.id]), [None, None]);

    let before = entities(&editor);
    editor.drag(at(160.0, 0.0), at(-60.0, 0.0));
    let order: Vec<Uuid> = entities(&editor).iter().map(|held| held.id).collect();
    assert_eq!(order, [frame.id, drawn[0], drawn[1], mark.id, outside]);
    assert_eq!(holders(&editor, [mark.id]), [Some(frame.id)]);
    undo(&mut editor);
    assert_eq!(entities(&editor), before, "a drop is one step");
    editor.advance(std::time::Duration::from_secs(1));

    editor.drag(at(160.0, 0.0), at(-60.0, 0.0));
    let dropped = entities(&editor);
    apply(
        &mut editor,
        InfiniteCanvasOperation::Update {
            entities: vec![{
                let mut moved = frame.clone();
                moved.center_at(CanvasPoint::new(-60.0, 40.0));
                moved
            }],
        },
    );
    let center = |all: &[CanvasEntity], id| {
        let held = all.iter().find(|held| held.id == id).unwrap();
        (held.transform().center.x, held.transform().center.y)
    };
    let (was, now) = (
        center(&dropped, mark.id),
        center(&entities(&editor), mark.id),
    );
    assert_eq!(now, (was.0, was.1 + 40.0));

    let [x, y] = [now.0, now.1];
    editor.drag(at(x, y), at(160.0, 0.0));
    assert_eq!(holders(&editor, [mark.id]), [None], "dropped beside it");
}
