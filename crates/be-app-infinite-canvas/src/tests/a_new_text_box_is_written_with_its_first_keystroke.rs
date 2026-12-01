use super::*;

#[test]
fn a_new_text_box_is_written_with_its_first_keystroke() {
    let mut peer = editor(&[]);
    let mut editor = editor(&[]);
    editor.store().take_written(None);
    let at = editor.rect_of("infinite-canvas.canvas").center();
    editor.click("infinite-canvas.dock.tool.Text");
    editor.click(at);

    let field = edited_text(&editor).expect("the click drafts a text box and edits it");
    assert!(editor.document().find_test_id(&field).is_some());
    assert!(entities(&editor).is_empty(), "the click writes nothing");
    assert!(
        editor.store().take_written(None).is_empty(),
        "a peer is sent nothing before the first keystroke"
    );

    editor.type_text("Hi");
    sync(&mut editor, &mut peer);
    let written: Vec<String> = entities(&editor)
        .iter()
        .map(|entity| entity.text.to_str_lossy().into_owned())
        .collect();
    assert_eq!(written, ["Hi"], "typing writes the box with its text");
    assert_eq!(
        entities(&peer).len(),
        1,
        "the peer sees the box once it is typed into"
    );

    undo(&mut editor);
    assert!(
        entities(&editor).is_empty(),
        "the box and its typing are one step"
    );
}
