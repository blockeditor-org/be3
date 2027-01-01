use super::*;
use be_sdk_beui::beui::{Key, Modifiers};
use be_type_infinite_canvas::CanvasTextAlign;

#[test]
fn the_inspector_arranges_and_sets_what_is_selected() {
    let one = slab(1, CanvasPoint::new(-80.0, 0.0));
    let text = placed(2, CanvasShape::Text, CanvasPoint::new(80.0, 20.0));
    let size = Vec2::new(900.0, 1500.0);
    let canvas = vector(vec![one, text]);
    let mut editor = open(&canvas, false, &[]);
    editor.set_size(size);
    editor.key(Key::A, Modifiers::CTRL);
    editor.settle();
    editor.click("infinite-canvas.align-text.Right");
    editor.settle();
    let aligned = entities(&editor)
        .into_iter()
        .find(|entity| entity.shape == CanvasShape::Text)
        .expect("it is on the canvas");
    assert_eq!(aligned.text_style.alignment, CanvasTextAlign::Right);
    editor.snapshot("the_inspector_of_several_things");
    editor.snapshot_light_and_on_e_paper("the_inspector_of_several_things");
    editor.body_text(24.0);
    editor.settle();
    editor.snapshot("the_inspector_in_large_text");
}
