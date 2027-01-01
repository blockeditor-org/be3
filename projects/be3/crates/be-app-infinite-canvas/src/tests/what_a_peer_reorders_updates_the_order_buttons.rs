use super::*;

#[test]
fn what_a_peer_reorders_updates_the_order_buttons() {
    let shapes: Vec<CanvasEntity> = (1..=3)
        .map(|index| {
            let at = CanvasPoint::new(index as f32 * 150.0 - 300.0, 0.0);
            placed(index, CanvasShape::Rectangle, at)
        })
        .collect();
    let mut editor = vector_editor(&shapes);
    editor.click(format!("infinite-canvas.layer.{}.row", shapes[0].id));
    let order = |editor: &BeuiTest<CanvasRoot>| {
        let ids = entities(editor).into_iter().map(|entity| entity.id);
        ids.collect::<Vec<_>>()
    };
    let before = order(&editor);
    editor.click("infinite-canvas.arrange.canvas.send-to-back");
    assert_eq!(order(&editor), before, "it is at the back already");

    apply(
        &mut editor,
        InfiniteCanvasOperation::Reorder {
            ids: vec![shapes[0].id],
            movement: be_type_infinite_canvas::CanvasLayerMove::BringToFront,
        },
    );
    assert_ne!(order(&editor), before);
    editor.click("infinite-canvas.arrange.canvas.send-to-back");
    assert_eq!(order(&editor), before, "a peer brought it to the front");
}
