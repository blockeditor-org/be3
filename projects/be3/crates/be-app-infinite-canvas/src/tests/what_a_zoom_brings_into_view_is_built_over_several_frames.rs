use super::*;
use be_sdk_beui::beui::{Rect, pos2};

#[test]
fn what_a_zoom_brings_into_view_is_built_over_several_frames() {
    let shapes: Vec<CanvasEntity> = (0..450)
        .map(|index| {
            let at = CanvasPoint::new(
                (index % 30) as f32 * 300.0 - 4_350.0,
                (index / 30) as f32 * 300.0 - 2_100.0,
            );
            placed(index + 1, CanvasShape::Rectangle, at)
        })
        .collect();
    let mut editor = editor(&shapes);
    let size = editor.rect().size();
    editor.set_view(Rect::from_min_size(pos2(0.0, 0.0), size), 1.0);
    editor.run();
    editor.settle();
    let nodes = |editor: &BeuiTest<CanvasRoot>| editor.document().performance().latest().nodes;
    let near = nodes(&editor);

    editor.set_view(
        Rect::from_center_size(pos2(size.x / 2.0, size.y / 2.0), size * 0.05),
        0.05,
    );
    let mut grown = vec![near];
    for _ in 0..20 {
        editor.step(Vec::new());
        grown.push(nodes(&editor));
    }
    editor.settle();
    let whole = nodes(&editor) - near;
    assert!(whole >= 400, "the zoom built {whole} nodes");
    let most = grown
        .windows(2)
        .map(|pair| pair[1].saturating_sub(pair[0]))
        .max();
    let most = most.expect("frames ran");
    assert!(
        most <= whole / 3,
        "one frame built {most} of {whole} nodes: {grown:?}"
    );

    editor.set_view(Rect::from_min_size(pos2(0.0, 0.0), size), 1.0);
    editor.run();
    editor.settle();
    assert_eq!(
        nodes(&editor),
        near,
        "zoomed in again, the rest is let go of"
    );
}
