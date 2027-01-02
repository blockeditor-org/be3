use super::*;

#[test]
fn a_tall_picture_in_a_wide_window_is_as_high_as_it_shows() {
    let mut editor = editor_in(Vec2::new(1100.0, 800.0), Sides::ZERO);
    let tall = place(&editor, 0);
    assert!((tall.height() - (page(&editor) - AROUND)).abs() < 2.0);
    see_first(&mut editor);
    editor.snapshot("a_tall_picture_in_a_text_in_a_wide_window");
    editor.set_size(Vec2::new(1100.0, 600.0));
    let lower = place(&editor, 0);
    assert!((lower.height() - (page(&editor) - AROUND)).abs() < 2.0);
}
