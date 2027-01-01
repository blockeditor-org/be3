use super::*;

#[test]
fn tapping_a_picture_partly_in_view_scrolls_nothing() {
    let (editor, _) = linking(picture([360, 2000]));
    let mut editor = editor.with_size(Vec2::new(360.0, 760.0)).on_phone();
    editor.run();
    editor.scroll("text.surface", Vec2::new(0.0, 300.0));
    editor.settle();
    let place = |editor: &BeuiTest<TextRoot>| shown_block(editor).expect("it is placed").rect;
    let before = place(&editor);
    assert!(before.min.y < -100.0, "{before:?} was scrolled");
    let middle = beui::Pos2::new(180.0, 380.0);
    editor.tap(middle);
    editor.settle();
    assert_eq!(place(&editor), before, "a tap leaves it there");
    editor.snapshot("a_tall_picture_in_a_text_tapped_on_a_phone");

    let (editor, _) = linking(picture([360, 2000]));
    let mut editor = editor.with_size(Vec2::new(360.0, 760.0));
    editor.run();
    editor.scroll("text.surface", Vec2::new(0.0, 300.0));
    editor.settle();
    let before = place(&editor);
    editor.click(middle);
    editor.settle();
    assert_eq!(place(&editor), before, "and so does a click");
}
