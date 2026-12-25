use super::*;
use be_sdk_beui::beui::{Rect, pos2};
use be_sdk_beui::reactive::live_values;

/// Shapes out of view let go of their signals with no edit to sweep them, and a few that come
/// into view are built in the frame that brings them, however many others were deleted before.
#[test]
fn shapes_that_were_deleted_hold_nothing_up_and_keep_no_signals() {
    let near = (0..60).map(|index| {
        let at = CanvasPoint::new(
            (index % 10) as f32 * 40.0 - 200.0,
            (index / 10) as f32 * 40.0,
        );
        placed(index + 1, CanvasShape::Rectangle, at)
    });
    let far = (0..10).map(|index| {
        let at = CanvasPoint::new(20_000.0 + index as f32 * 40.0, 0.0);
        placed(index + 101, CanvasShape::Rectangle, at)
    });
    let near: Vec<CanvasEntity> = near.collect();
    let all: Vec<CanvasEntity> = near.iter().cloned().chain(far).collect();
    let mut editor = editor(&all);
    editor.settle();
    let size = editor.rect().size();
    let look_at = |editor: &mut BeuiTest<CanvasRoot>, x: f32| {
        let center = pos2(size.x / 2.0 - x, size.y / 2.0);
        editor.set_view(Rect::from_center_size(center, size), 1.0);
        editor.step(Vec::new());
    };
    let nodes = |editor: &BeuiTest<CanvasRoot>| editor.document().performance().latest().nodes;

    let (held_nodes, held_values) = (nodes(&editor), live_values());
    look_at(&mut editor, 10_000.0);
    editor.settle();
    let empty = nodes(&editor);
    assert!(empty + 60 <= held_nodes);
    let let_go = held_values.saturating_sub(live_values());
    assert!(
        let_go > 60 * 10,
        "sixty shapes out of view let go of {let_go} values"
    );

    look_at(&mut editor, 0.0);
    editor.settle();
    assert_eq!(nodes(&editor), held_nodes);
    apply(
        &mut editor,
        InfiniteCanvasOperation::Remove {
            ids: near.iter().map(|shape| shape.id).collect(),
        },
    );
    editor.settle();
    look_at(&mut editor, 20_000.0);
    let first = nodes(&editor);
    editor.settle();
    assert!(first >= empty + 10, "{first} nodes, {empty} before");
    assert_eq!(first, nodes(&editor), "all ten in the first frame");
}
