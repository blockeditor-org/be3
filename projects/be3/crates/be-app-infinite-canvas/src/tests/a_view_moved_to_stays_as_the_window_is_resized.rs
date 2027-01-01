use super::*;

#[test]
fn a_view_moved_to_stays_as_the_window_is_resized() {
    let mut editor = editor(&[card()]);
    assert_eq!(editor.label("editor.zoom"), "100%");
    let shape = format!("infinite-canvas.entity.{}", card().id);
    let middle = |editor: &BeuiTest<CanvasRoot>| {
        editor.rect_of("infinite-canvas.stage").center() - editor.rect_of(&shape).center()
    };
    let looked = beui::Pos2::new(60.0, -30.0);
    look(&mut editor, looked, 2.0);
    editor.settle();
    let before = middle(&editor);

    editor.set_size(Vec2::new(1300.0, 860.0));
    editor.settle();
    assert_eq!(editor.label("editor.zoom"), "200%");
    let after = middle(&editor);
    assert!((after - before).length() < 0.01, "{before:?} to {after:?}");
}
