use super::*;
use be_sdk_beui::beui::{Key, Modifiers};

#[test]
fn a_caret_stays_where_it_is_as_its_text_is_let_out_of_its_frame() {
    let mut frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let mut outer = group();
    outer.id = Uuid::from_u128(8);
    frame.name_holder(outer.id);
    let mark = slab(1, CanvasPoint::new(160.0, 0.0));
    let mut editor = vector_editor(&[outer.clone(), frame.clone(), mark.clone()]);
    let at = on_screen(&editor, &mark)(-100.0, -50.0);
    let let_out = |editor: &mut BeuiTest<CanvasRoot>, id: Uuid| {
        apply(editor, InfiniteCanvasOperation::Ungroup { ids: vec![id] });
        editor.settle();
    };
    let written = |editor: &BeuiTest<CanvasRoot>| {
        let all = entities(editor).into_iter();
        let mut texts = all.filter(|held| held.shape == CanvasShape::Text);
        let text = texts.next().expect("a text box");
        (text.holder(), text.text.to_str_lossy().into_owned())
    };

    editor.click("infinite-canvas.dock.tool.Text");
    editor.click(at);
    editor.type_text("H");
    assert_eq!(written(&editor), (Some(frame.id), "H".to_owned()));
    let_out(&mut editor, frame.id);
    editor.type_text("i you");
    assert_eq!(written(&editor), (Some(outer.id), "Hi you".to_owned()));

    for _ in 0.."you".len() {
        editor.key(Key::ArrowLeft, Modifiers::SHIFT);
    }
    let_out(&mut editor, outer.id);
    editor.type_text("all");
    assert_eq!(
        written(&editor),
        (None, "Hi all".to_owned()),
        "what is selected"
    );
}
