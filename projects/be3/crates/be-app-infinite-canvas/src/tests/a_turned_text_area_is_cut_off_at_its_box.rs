use super::*;
use be_sdk_beui::be_block_content::be_block_model::RichText;
use beui_text_editor_core::Value;
use beui_text_editor_core::schema::basic::{LINK, mark_value};

/// A text with a link is drawn by a text area, turned as its box is.
#[test]
fn a_turned_text_area_is_cut_off_at_its_box() {
    let mut note = card();
    note.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(160.0, 80.0),
        0.5,
    ));
    note.text = RichText::new(
        "Many more words than the box has any room for, all told, to the very end",
        vec![mark_value(0..4, LINK, Value::text("https://a.b"))],
    );
    let mut editor = editor(std::slice::from_ref(&note));
    assert!(editor.shown(&*format!("infinite-canvas.text.{}", note.id)));
    editor.snapshot("a_turned_text_area_is_cut_off_at_its_box");
}
