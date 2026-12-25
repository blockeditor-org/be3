use super::*;

#[test]
fn focusing_a_card_asks_the_host_to_pan_to_it() {
    let (mut test, editor) = editor();

    test.set_view(
        Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(880.0, 580.0)),
        1.0,
    );
    test.run();
    let canvas = editor.content_rect();
    test.take_view_changes();

    test.click("pan_zoom.focus.6");

    let changes = test.take_view_changes();
    let [ViewChange::Show(target)] = changes.as_slice() else {
        panic!("it asks for one view: {changes:?}");
    };
    assert!(target.world.distance(pos2(450.0, 490.0)) < 0.01);
    assert!(target.at.distance(canvas.center()) < 0.01);
    assert_eq!(target.scale, None, "at the zoom it has");
}
