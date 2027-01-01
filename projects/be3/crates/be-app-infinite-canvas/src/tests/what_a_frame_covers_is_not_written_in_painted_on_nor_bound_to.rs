use super::*;

#[test]
fn what_a_frame_covers_is_not_written_in_painted_on_nor_bound_to() {
    let below = slab(1, CanvasPoint::default());
    let layer = raster_layer(2, CanvasPoint::default(), 32);
    let lower = frame(8, CanvasPoint::default(), CanvasPoint::new(80.0, 60.0));
    let above = frame(9, CanvasPoint::default(), CanvasPoint::new(300.0, 240.0));
    let all = [below.clone(), layer.clone(), lower, above];
    let mut editor = vector_editor(&all);
    let center = editor.rect_of("infinite-canvas.canvas").center();
    editor.double_click(center);
    let written = edited_text(&editor).expect("a text is begun on the frame");
    assert!(!written.ends_with(&below.id.to_string()));

    let mut editor = vector_editor(&all);
    editor.click(center + Vec2::new(40.0, 0.0));
    assert_eq!(
        editor.label("infinite-canvas.selection"),
        "Canvas",
        "nor is the edge of a frame below it picked"
    );

    editor.click("infinite-canvas.dock.tool.Arrow");
    editor.drag(center + Vec2::new(-120.0, 90.0), center);
    let held = entities(&editor);
    let arrow = held.iter().find(|held| held.shape == CanvasShape::Path);
    let arrow = arrow.expect("an arrow was drawn");
    assert!(arrow.bindings.iter().all(Option::is_none));

    let mut editor = raster_editor(&all);
    editor.click("infinite-canvas.dock.tool.pencil");
    editor.click(editor.rect_of("infinite-canvas.canvas").center());
    assert_eq!(painted(&raster_of(&editor, layer.id)), 0);
    assert_eq!(rasters(&editor).len(), 2, "it goes on a layer of its own");
}
