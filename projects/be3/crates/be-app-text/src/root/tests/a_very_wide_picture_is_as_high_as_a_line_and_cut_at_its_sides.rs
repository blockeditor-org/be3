use super::*;

#[test]
fn a_very_wide_picture_is_as_high_as_a_line_and_cut_at_its_sides() {
    let (editor, _) = linking(picture([3000, 30]));
    let mut editor = editor.with_size(Vec2::new(360.0, 760.0)).on_phone();
    editor.run();
    let shown = editor.rect_of("text.embed.0");
    assert_eq!(shown.height(), 24.0);
    assert!((300.0..=360.0).contains(&shown.width()), "{shown:?}");
    let placed = shown_block(&editor).expect("the picture is placed").rect;
    assert_eq!(placed.size(), Vec2::new(2400.0, 24.0));
    editor.snapshot("a_very_wide_picture_is_as_high_as_a_line_and_cut_at_its_sides");
}
