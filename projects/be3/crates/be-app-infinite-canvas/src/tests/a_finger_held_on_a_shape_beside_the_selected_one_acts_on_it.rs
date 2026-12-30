use super::*;
use be_sdk_beui::beui::TouchPhase;

#[test]
fn a_finger_held_on_a_shape_beside_the_selected_one_acts_on_it() {
    let shapes = [(1, -100.0), (2, 100.0)].map(|(id, x)| {
        let mut shape = card();
        shape.id = Uuid::from_u128(id);
        shape.center_at(CanvasPoint::new(x, shape.transform().center.y));
        shape.set_size(CanvasPoint::new(80.0, 80.0));
        shape
    });
    let mut editor = vector_phone(&shapes);
    let [first, second] = [&shapes[0], &shapes[1]].map(|shape| {
        let shape = editor.rect_of(&format!("infinite-canvas.entity.{}", shape.id));
        shape.center()
    });
    editor.fingers(TouchPhase::Start, &[(1, first)]);
    editor.fingers(TouchPhase::End, &[(1, first)]);

    editor.fingers(TouchPhase::Start, &[(1, second)]);
    editor.advance(std::time::Duration::from_secs(1));
    editor.run();
    editor.fingers(TouchPhase::End, &[(1, second)]);
    editor.settle();
    editor.tap("infinite-canvas.menu.canvas.delete");
    assert_eq!(entities(&editor), vec![shapes[0].clone()]);
}
