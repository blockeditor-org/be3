use super::*;
use be_sdk_beui::beui::{Key, Modifiers};

#[test]
fn the_arrow_keys_and_a_group_keep_a_thing_in_what_holds_it() {
    let frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    let group = group();
    let mut inside = slab(1, CanvasPoint::new(-60.0, 0.0));
    inside.set_size(CanvasPoint::new(20.0, 20.0));
    inside.center_at(CanvasPoint::new(-60.0, 0.0));
    inside.name_holder(frame.id);
    let mut members = [2, 3].map(|index| slab(index, CanvasPoint::new(160.0, index as f32 * 70.0)));
    for member in &mut members {
        member.name_holder(group.id);
    }
    let mut editor = vector_editor(&[
        frame.clone(),
        inside.clone(),
        group.clone(),
        members[0].clone(),
        members[1].clone(),
    ]);
    let at = on_screen(&editor, &members[0]);

    editor.click(at(-60.0, 0.0));
    for _ in 0..15 {
        editor.key(Key::ArrowRight, Modifiers::SHIFT);
    }
    let x = entities(&editor)[1].transform().center.x;
    assert!(x > 60.0, "it is beside the frame: {x}");
    assert_eq!(holders(&editor, [inside.id]), [Some(frame.id)]);

    // Into the group, and one of its members onto the frame.
    let from = at(160.0, 140.0);
    editor.click(from);
    editor.click(from);
    editor.advance(std::time::Duration::from_secs(1));
    editor.run();
    editor.drag(from, at(-60.0, 60.0));
    assert_eq!(
        holders(&editor, [members[0].id, members[1].id]),
        [Some(group.id); 2]
    );
}
