use super::*;
use be_sdk_beui::beui::Modifiers;

#[test]
fn layers_dropped_leave_out_one_deleted_meanwhile() {
    let mut frame = frame(
        9,
        CanvasPoint::new(-160.0, 0.0),
        CanvasPoint::new(140.0, 160.0),
    );
    frame.center_at(CanvasPoint::new(-160.0, 0.0));
    let slabs = [(1, 0.0), (2, 100.0)].map(|(id, x)| slab(id, CanvasPoint::new(x, 0.0)));
    let [one, two] = slabs.clone().map(|slab| slab.id);
    let mut all = vec![frame.clone()];
    all.extend(slabs);
    let mut editor = vector_editor(&all);
    editor.click(layer(&editor, one).center());
    editor.hold_modifiers(Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    });
    editor.click(layer(&editor, two).center());
    editor.hold_modifiers(Modifiers::NONE);

    let grab = layer(&editor, one).center();
    editor.down(grab, PointerButton::Primary);
    editor.hover(grab + Vec2::new(0.0, 8.0));
    apply(
        &mut editor,
        InfiniteCanvasOperation::Remove { ids: vec![two] },
    );
    editor.settle();
    let into = layer(&editor, frame.id).center();
    editor.hover(into);
    editor.settle();
    editor.up(into, PointerButton::Primary);
    editor.settle();
    assert_eq!(holders(&editor, [one]), [Some(frame.id)]);
}
