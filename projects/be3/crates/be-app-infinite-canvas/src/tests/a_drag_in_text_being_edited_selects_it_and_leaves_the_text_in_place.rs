use super::*;
use be_sdk_beui::beui::pos2;
use std::time::Duration;

#[test]
fn a_drag_in_text_being_edited_selects_it_and_leaves_the_text_in_place() {
    let mut note = entity(Uuid::from_u128(1));
    note.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(240.0, 40.0),
        0.0,
    ));
    note.shape = CanvasShape::Text;
    note.text = "Hello world".into();
    let mut editor = editor(std::slice::from_ref(&note));
    let field = format!("infinite-canvas.text.{}", note.id);
    let rect = editor.rect_of(&format!("infinite-canvas.entity.{}", note.id));

    editor.double_click(pos2(rect.right() - 4.0, rect.center().y));
    assert_eq!(
        entities(&editor)[0].transform(),
        note.transform(),
        "starting to edit text leaves its box as it was"
    );
    let rect = editor.rect_of(&field);
    let y = rect.center().y;

    editor.advance(Duration::from_secs(1));
    editor.run();
    editor.drag(pos2(rect.left() + 2.0, y), pos2(rect.right() - 2.0, y));
    assert_eq!(
        entities(&editor)[0].transform(),
        note.transform(),
        "a drag in the text being edited leaves it where it is"
    );
    editor.type_text("Hi there");
    assert_eq!(
        entities(&editor)[0].text.to_str_lossy(),
        "Hi there",
        "the drag selected the text it crossed"
    );

    let rect = editor.rect_of(&field);
    editor.advance(Duration::from_secs(1));
    editor.run();
    editor.double_click(pos2(rect.left() + 12.0, rect.center().y));
    editor.type_text("you");
    assert_eq!(
        entities(&editor)[0].text.to_str_lossy(),
        "you there",
        "a double-click in the text being edited selects a word"
    );

    let rect = editor.rect_of(&field);
    editor.advance(Duration::from_secs(1));
    editor.run();
    for _ in 0..3 {
        editor.click(pos2(rect.left() + 4.0, rect.center().y));
    }
    editor.run();
    editor.type_text("All");
    assert_eq!(
        entities(&editor)[0].text.to_str_lossy(),
        "All",
        "a triple-click in the text being edited selects all of it"
    );

    editor.advance(Duration::from_secs(1));
    editor.run();
    editor.click(rect.center() + Vec2::new(0.0, 200.0));
    editor.type_text("?");
    assert_eq!(
        entities(&editor)[0].text.to_str_lossy(),
        "All",
        "a press outside the text stops editing it"
    );
}
