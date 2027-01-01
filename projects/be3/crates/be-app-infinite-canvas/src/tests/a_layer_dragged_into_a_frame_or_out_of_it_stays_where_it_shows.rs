use super::*;
use be_sdk_beui::beui::Modifiers;

#[test]
fn a_layer_dragged_into_a_frame_or_out_of_it_stays_where_it_shows() {
    let mut frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 160.0),
    );
    frame.center_at(CanvasPoint::new(-40.0, 10.0));
    let [mut held, one, two] =
        [(1, -40.0), (2, 150.0), (3, 210.0)].map(|(id, x)| slab(id, CanvasPoint::new(x, 10.0)));
    held.name_holder(frame.id);
    let mut editor = vector_editor(&[frame.clone(), held.clone(), one.clone(), two.clone()]);
    let ids = [held.id, one.id, two.id];
    let shown = |editor: &BeuiTest<CanvasRoot>| {
        ids.map(|id| editor.rect_of(&format!("infinite-canvas.entity.{id}")))
    };
    let (start, places) = (entities(&editor), shown(&editor));
    let into = Some(frame.id);

    let row = layer(&editor, frame.id).center();
    let grab = layer(&editor, one.id).center();
    editor.down(grab, PointerButton::Primary);
    editor.hover(grab + Vec2::new(0.0, 8.0));
    editor.hover(row);
    editor.settle();
    editor.snapshot("a_layer_dragged_into_a_frame_or_out_of_it_stays_where_it_shows");
    editor.up(row, PointerButton::Primary);
    editor.settle();
    assert_eq!(holders(&editor, ids), [into, into, None]);
    assert_eq!(shown(&editor), places);
    assert!(
        layer(&editor, one.id).top() < layer(&editor, held.id).top(),
        "on top of what the frame held"
    );
    undo(&mut editor);
    assert_eq!(entities(&editor), start, "a drag is one step");

    editor.click(layer(&editor, one.id).center());
    editor.hold_modifiers(Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    });
    editor.click(layer(&editor, two.id).center());
    editor.hold_modifiers(Modifiers::NONE);
    assert_eq!(
        editor.label("infinite-canvas.selection"),
        "2 objects selected"
    );
    let row = layer(&editor, frame.id).center();
    editor.drag(layer(&editor, two.id).center(), row);
    editor.settle();
    assert_eq!(holders(&editor, ids), [into; 3], "both that are selected");
    assert_eq!(shown(&editor), places);

    // Past the last row is past all that is on the canvas itself.
    let last = layer(&editor, held.id);
    let below = last.left_bottom() + Vec2::new(4.0, last.height());
    editor.drag(layer(&editor, one.id).center(), below);
    editor.settle();
    assert_eq!(holders(&editor, ids), [into, None, None]);
    assert_eq!(shown(&editor), places);
}
