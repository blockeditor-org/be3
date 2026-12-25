use super::*;
use be_sdk_beui::beui::{Rect, pos2};

/// The nodes a canvas of `count` shapes holds once it settles, seen at `scale`.
fn nodes(count: u128, scale: f32) -> usize {
    nodes_after(count, &[scale])
}

/// The same, once it has settled at each of `scales` in turn.
fn nodes_after(count: u128, scales: &[f32]) -> usize {
    let columns = 70;
    let shapes: Vec<CanvasEntity> = (0..count)
        .map(|index| {
            let (column, row) = (index % columns, index / columns);
            let at = CanvasPoint::new(
                (column as f32 - columns as f32 / 2.0) * 130.0,
                (row as f32 - (count / columns) as f32 / 2.0) * 130.0,
            );
            let mut shape = placed(index + 1, CanvasShape::Rectangle, at);
            shape.transform.size = CanvasPoint::new(100.0, 100.0);
            shape
        })
        .collect();
    let mut editor = editor(&shapes);
    let size = editor.rect().size();
    let center = pos2(size.x / 2.0, size.y / 2.0);
    for scale in scales {
        editor.set_view(Rect::from_center_size(center, size * *scale), *scale);
        editor.run();
        editor.settle();
    }
    editor.document().performance().latest().nodes
}

#[test]
fn what_is_tiny_or_more_than_can_be_built_is_drawn_without_nodes() {
    let few = nodes(1, 0.1);
    // Those in view as it opened, at full size, are built, and stay.
    let tiny = nodes(1_000, 0.02);
    assert!(
        tiny < few + 300,
        "two pixels wide, a thousand hold {tiny} nodes and one {few}"
    );
    assert!(nodes(1_000, 0.1) > few + 1_000);
    let many = nodes(4_900, 0.1);
    assert!(
        many < few + 300,
        "more of one size than are built hold {many} nodes"
    );

    // 800 by 600 is some 25 by 18 of them, and the window may be larger still.
    let near = nodes_after(4_900, &[0.1, 0.15, 0.25]);
    assert!(
        near > few + 450,
        "zoomed in, those in view are built: {near}"
    );
}
