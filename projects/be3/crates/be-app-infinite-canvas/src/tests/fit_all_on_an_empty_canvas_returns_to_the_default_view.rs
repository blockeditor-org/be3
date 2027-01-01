use super::*;

#[test]
fn fit_all_on_an_empty_canvas_returns_to_the_default_view() {
    let mut far = card();
    far.center_at(CanvasPoint::new(3000.0, -2000.0));
    let mut editor = editor(std::slice::from_ref(&far));
    let canvas = clear(&editor);

    editor.click("editor.zoom_fit");
    editor.settle();
    editor.click("editor.zoom_in");
    editor.settle();
    assert_ne!(editor.label("editor.zoom"), "100%");
    apply(
        &mut editor,
        InfiniteCanvasOperation::Remove { ids: vec![far.id] },
    );
    editor.run();
    assert!(entities(&editor).is_empty());

    editor.click("editor.zoom_fit");
    editor.settle();

    assert_eq!(editor.label("editor.zoom"), "100%");
    let mut home = card();
    home.center_at(CanvasPoint::new(0.0, 0.0));
    apply(
        &mut editor,
        InfiniteCanvasOperation::Add {
            entity: Box::new(home.clone()),
            pixels: None,
        },
    );
    editor.run();
    let shown = editor.rect_of(&format!("infinite-canvas.entity.{}", home.id));
    assert!(
        (shown.center() - canvas.center()).length() < 1.0,
        "the origin is back in the middle, a shape there at {shown:?} in {canvas:?}"
    );
    editor.snapshot("fit_all_on_an_empty_canvas_returns_to_the_default_view");
}
