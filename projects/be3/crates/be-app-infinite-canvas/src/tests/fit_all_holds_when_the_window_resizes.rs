use super::*;

#[test]
fn fit_all_holds_when_the_window_resizes() {
    let mut far = card();
    far.center_at(CanvasPoint::new(3000.0, -2000.0));
    let mut editor = editor(std::slice::from_ref(&far));
    let entity = format!("infinite-canvas.entity.{}", far.id);

    let beside = |editor: &BeuiTest<CanvasRoot>| {
        let canvas = editor.rect_of("infinite-canvas.canvas");
        editor.rect_of(&entity).center() - canvas.center()
    };
    editor.click("editor.zoom_fit");
    editor.settle();
    let before = beside(&editor);
    let zoom = editor.label("editor.zoom");
    editor.set_size(Vec2::new(1300.0, 860.0));

    assert_eq!(
        editor.label("editor.zoom"),
        zoom,
        "the canvas keeps the zoom Fit all chose rather than going back to its origin"
    );
    let after = beside(&editor);
    assert!(
        (after - before).length() < 1.0,
        "and what is in the middle, {before:?} to {after:?}"
    );
}
