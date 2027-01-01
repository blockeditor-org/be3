use super::*;

/// The box is written with its first keystroke: one whose frame is gone by then is on the canvas.
#[test]
fn a_text_box_and_a_stroke_begun_on_a_frame_are_in_it() {
    let frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let mark = slab(1, CanvasPoint::new(160.0, 0.0));
    let canvas = [frame.clone(), mark.clone()];
    let mut editor = vector_editor(&canvas);
    let at = on_screen(&editor, &mark);
    let holders = |editor: &BeuiTest<CanvasRoot>, shape| {
        let all = entities(editor).into_iter();
        let of = all.filter(|held| held.shape == shape);
        of.map(|held| held.holder()).collect::<Vec<_>>()
    };

    editor.click("infinite-canvas.dock.tool.Pen");
    editor.drag(at(-100.0, 50.0), at(90.0, 80.0));
    assert_eq!(holders(&editor, CanvasShape::Freehand), [Some(frame.id)]);
    let base = editor.content::<CanvasContent>(None);

    editor.click("infinite-canvas.dock.tool.Text");
    editor.click(at(-100.0, -50.0));
    editor.type_text("Hi");
    assert_eq!(holders(&editor, CanvasShape::Text), [Some(frame.id)]);

    let mut editor = vector_editor(&canvas);
    editor.hold(None, base.clone());
    editor.run();
    editor.click("infinite-canvas.dock.tool.Text");
    editor.click(at(-100.0, -50.0));
    let ids = vec![frame.id];
    let mut gone = base.clone();
    gone.apply(&Canvas::edit_in(
        &base,
        &InfiniteCanvasOperation::Remove { ids },
    ));
    editor.hold(None, gone);
    editor.run();
    editor.type_text("Hi");
    assert_eq!(holders(&editor, CanvasShape::Text), [None]);
    let written = entities(&editor);
    let written = written.iter().find(|held| held.shape == CanvasShape::Text);
    assert_eq!(
        written.map(|held| held.text.to_str_lossy()).as_deref(),
        Some("Hi")
    );
}
