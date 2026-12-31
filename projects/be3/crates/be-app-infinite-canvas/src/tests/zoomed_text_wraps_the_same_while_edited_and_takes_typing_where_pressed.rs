use super::*;
use be_sdk_beui::beui::native::with_reactive_scope;
use be_sdk_beui::beui::styled::{TextAreaApi, TextAreaSurfaceApi};
use be_sdk_beui::beui::{Key, Modifiers, Pos2, Rect, pos2};
use be_type_infinite_canvas::CanvasTextStyle;

fn zoom_to(editor: &mut BeuiTest<CanvasRoot>, label: &str) {
    for _ in 0..8 {
        if editor.label("editor.zoom") == label {
            return;
        }
        editor.click("editor.zoom_in");
        editor.settle();
    }
    assert_eq!(editor.label("editor.zoom"), label);
}

fn index_at(editor: &mut BeuiTest<CanvasRoot>, field: &str, at: Pos2) -> usize {
    let mut document = editor.document_mut();
    let node = document.find_test_id(field).expect("the text is drawn");
    let surface = document.api::<TextAreaSurfaceApi>(node).surface();
    let text = document.api::<TextAreaApi>(surface);
    with_reactive_scope(&mut document, || text.index_at(at))
}

#[test]
fn zoomed_text_wraps_the_same_while_edited_and_takes_typing_where_pressed() {
    let text = "The quick brown fox jumps over the lazy dog and runs off again";
    let mut note = entity(Uuid::from_u128(1));
    note.shape = CanvasShape::Text;
    note.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(150.0, 140.0),
        0.0,
    ));
    note.text_style = CanvasTextStyle {
        wrap: true,
        ..CanvasTextStyle::default()
    };
    note.text = text.into();
    let mut editor = editor(std::slice::from_ref(&note));
    let field = format!("infinite-canvas.text.{}", note.id);
    zoom_to(&mut editor, "125%");

    let item = format!("infinite-canvas.entity.{}", note.id);
    let resting = editor.rect_of(&item);
    let shown = drawn_words(&editor);
    editor.double_click(pos2(resting.left() + 8.0, resting.top() + 8.0));
    assert_eq!(editor.rect_of(&item), resting, "the text stays put to edit");
    assert!(editor.rect_of(&field).height() > 0.0);
    assert_eq!(
        drawn_words(&editor),
        shown,
        "the text wraps the same while it is edited"
    );
    editor.key(Key::Escape, Modifiers::NONE);

    let band = editor.content_rect().expect("the canvas reports its stage");
    editor.set_view(
        Rect::from_center_size(band.center(), band.size() * 2.0),
        2.0,
    );
    editor.settle();
    assert_eq!(editor.label("editor.zoom"), "200%");
    let pressed = editor.rect_of(&item).center();
    editor.double_click(pressed);
    let at = index_at(&mut editor, &field, pressed);
    assert!(0 < at && at < text.len(), "the press lands inside the text");
    editor.type_text("!");
    let mut written = text.to_owned();
    written.insert(at, '!');
    assert_eq!(
        entities(&editor)[0].text.to_str_lossy(),
        written,
        "typing at the zoom lands where the text was pressed"
    );
    editor.snapshot("zoomed_text_being_edited");
}
