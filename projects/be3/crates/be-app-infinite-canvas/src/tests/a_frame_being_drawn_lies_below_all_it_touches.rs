use super::*;

/// From the first move on and for a peer too, what is touched later but listed lower as well.
#[test]
fn a_frame_being_drawn_lies_below_all_it_touches() {
    let far = slab(1, CanvasPoint::new(60.0, 0.0));
    let near = slab(2, CanvasPoint::new(-100.0, 0.0));
    let apart = slab(3, CanvasPoint::new(0.0, 400.0));
    let mut editor = vector_editor(&[apart.clone(), far.clone(), near.clone()]);
    let at = on_screen(&editor, &near);
    let order = |editor: &BeuiTest<CanvasRoot>| {
        let held = entities(editor).into_iter();
        held.map(|held| {
            if held.is_frame() {
                0
            } else {
                held.id.as_u128()
            }
        })
        .collect::<Vec<_>>()
    };
    editor.click("infinite-canvas.dock.tool.Frame");
    editor.down(at(-200.0, -80.0), PointerButton::Primary);
    editor.hover(at(-90.0, 60.0));
    assert_eq!(order(&editor), [3, 1, 0, 2]);
    editor.hover(at(70.0, 80.0));
    assert_eq!(order(&editor), [3, 0, 1, 2]);
    editor.run();
    editor.snapshot("a_frame_being_drawn_lies_below_all_it_touches");
    editor.up(at(70.0, 80.0), PointerButton::Primary);
    let frame = entities(&editor).into_iter().find(CanvasEntity::is_frame);
    let frame = frame.expect("a frame was drawn").id;
    assert_eq!(holders(&editor, [far.id, near.id]), [None, Some(frame)]);
    assert_eq!(order(&editor), [3, 0, 2, 1]);
}
