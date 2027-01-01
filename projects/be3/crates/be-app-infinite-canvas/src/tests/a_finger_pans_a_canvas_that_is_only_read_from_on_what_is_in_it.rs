use super::*;

/// From on a thing, from on one that is selected and from where its handles would be.
#[test]
fn a_finger_pans_a_canvas_that_is_only_read_from_on_what_is_in_it() {
    let shape = slab(1, CanvasPoint::default());
    let mut editor = vector_phone(std::slice::from_ref(&shape));
    editor.host().set_editable(false);
    editor.run();
    let test_id = format!("infinite-canvas.entity.{}", shape.id);
    let by = Vec2::new(40.0, 30.0);
    for selected in [false, true] {
        if selected {
            editor.tap(&test_id);
            editor.settle();
            assert!(editor.shown("infinite-canvas.selection-bar"));
            // The next press is no second tap.
            editor.advance(std::time::Duration::from_secs(1));
            editor.run();
        }
        let shown = editor.rect_of(&test_id);
        let went = finger_drags(&mut editor, shown.center(), by, shape.id);
        assert!(went.x > 20.0 && went.y > 15.0, "{went:?}, {selected}");
        let corner = editor.rect_of(&test_id).right_bottom();
        let went = finger_drags(&mut editor, corner, -by, shape.id);
        assert!(went.x < -20.0 && went.y < -15.0, "{went:?}, {selected}");
    }
    assert_eq!(entities(&editor), [shape]);
}
