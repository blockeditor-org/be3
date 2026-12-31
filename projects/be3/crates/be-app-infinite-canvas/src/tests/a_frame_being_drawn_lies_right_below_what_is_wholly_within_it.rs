use super::*;

/// While it is drawn and for a peer too, and on top as long as it takes in nothing: what it is
/// drawn on, or only touches, it does not go under.
#[test]
fn a_frame_being_drawn_lies_right_below_what_is_wholly_within_it() {
    let mut back = slab(3, CanvasPoint::default());
    back.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(560.0, 360.0),
        0.0,
    ));
    let far = slab(1, CanvasPoint::new(60.0, 0.0));
    let near = slab(2, CanvasPoint::new(-100.0, 0.0));
    let mut editor = vector_editor(&[back, far.clone(), near.clone()]);
    let at = on_screen(&editor, &near);
    let order = |editor: &BeuiTest<CanvasRoot>| -> Vec<u128> {
        let held = entities(editor).into_iter();
        held.map(|held| match held.is_frame() {
            true => 0,
            false => held.id.as_u128(),
        })
        .collect()
    };
    let right = |by: f32| at(near.transform().size.x * 0.5 - 100.0 + by, 100.0);
    editor.click("infinite-canvas.dock.tool.Frame");
    editor.down(at(-200.0, -100.0), PointerButton::Primary);
    editor.hover(right(-10.0));
    assert_eq!(order(&editor), [3, 1, 2, 0], "it touches one");
    editor.hover(right(10.0));
    assert_eq!(order(&editor), [3, 1, 0, 2], "and takes it in");
    editor.hover(right(170.0));
    assert_eq!(order(&editor), [3, 0, 1, 2], "and the other");
    editor.hover(right(-10.0));
    assert_eq!(order(&editor), [3, 1, 2, 0], "and neither again");
    editor.hover(right(10.0));
    editor.run();
    editor.snapshot("a_frame_being_drawn_lies_right_below_what_is_wholly_within_it");
    editor.up(right(10.0), PointerButton::Primary);
    let frame = entities(&editor).into_iter().find(CanvasEntity::is_frame);
    let frame = frame.expect("a frame was drawn").id;
    assert_eq!(holders(&editor, [far.id, near.id]), [None, Some(frame)]);
    assert_eq!(order(&editor), [3, 1, 0, 2]);
}
