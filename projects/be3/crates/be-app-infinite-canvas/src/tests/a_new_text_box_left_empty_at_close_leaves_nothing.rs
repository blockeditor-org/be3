use super::*;

#[test]
fn a_new_text_box_left_empty_at_close_leaves_nothing() {
    let mut editor = editor(&[]);
    let store = editor.store();
    store.take_written(None);
    let at = editor.rect_of("infinite-canvas.canvas").center();
    editor.click("infinite-canvas.dock.tool.Text");
    editor.click(at);
    assert!(
        edited_text(&editor).is_some(),
        "the click drafts a text box"
    );

    drop(editor);
    store.detach_editors(None);
    assert!(
        store
            .content::<CanvasContent>(None)
            .root()
            .entities()
            .is_empty(),
        "closing the canvas leaves no empty text"
    );
    assert!(store.take_written(None).is_empty(), "nor a step to undo");
}
