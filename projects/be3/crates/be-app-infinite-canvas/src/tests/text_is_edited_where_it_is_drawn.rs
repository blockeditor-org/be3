use super::*;
use be_sdk_beui::beui::{Key, Modifiers, pos2};

#[test]
fn text_is_edited_where_it_is_drawn() {
    let mut label = entity(Uuid::from_u128(1));
    label.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(160.0, 40.0),
        0.0,
    ));
    label.shape = CanvasShape::Text;
    label.text = "Hello".into();
    let mut editor = editor(std::slice::from_ref(&label));
    let field = format!("infinite-canvas.text.{}", label.id);
    let item = format!("infinite-canvas.entity.{}", label.id);
    let resting = editor.rect_of(&item);

    editor.double_click(pos2(resting.right() - 4.0, resting.center().y));
    assert_eq!(editor.rect_of(&item), resting, "nothing moves to edit");
    assert_eq!(editor.rect_of(&field).center(), resting.center());

    editor.type_text("!");
    editor.snapshot("editing");
    editor.key(Key::Escape, Modifiers::NONE);
    editor.type_text("?");

    assert_eq!(
        entities(&editor)[0].text.to_str_lossy(),
        "Hello!",
        "typing lands at the caret, and Escape stops it"
    );
}
