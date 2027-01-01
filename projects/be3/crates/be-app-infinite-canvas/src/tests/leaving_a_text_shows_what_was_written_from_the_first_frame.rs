use super::*;
use be_sdk_beui::beui::{Input, Key, Keystroke, Modifiers};

#[test]
fn leaving_a_text_shows_what_was_written_from_the_first_frame() {
    let mut label = shaped(Uuid::from_u128(1), CanvasShape::Text);
    label.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(160.0, 40.0),
        0.0,
    ));
    label.text = "Before".into();
    let mut editor = editor(std::slice::from_ref(&label));
    let item = editor.rect_of(&format!("infinite-canvas.entity.{}", label.id));
    editor.double_click(item.center());
    editor.key(Key::A, Modifiers::CTRL);
    editor.type_text("After");
    let written = drawn_words(&editor);

    editor.step(vec![Input::Key(Keystroke {
        key: Some(Key::Escape),
        pressed: true,
        ..Keystroke::default()
    })]);
    let area = format!("infinite-canvas.text.{}", label.id);
    assert!(editor.document().find_test_id(&area).is_none());
    assert_eq!(drawn_words(&editor), written);
}
