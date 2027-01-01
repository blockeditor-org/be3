use super::*;
use be_sdk_beui::beui::Key;
use be_sdk_beui::beui::Modifiers;

#[test]
fn a_group_with_a_frame_in_it_is_resized_and_moved_with_each_thing_once() {
    let mut group = group();
    group.id = Uuid::from_u128(8);
    let mut frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(200.0, 200.0),
    );
    frame.name_holder(group.id);
    let mut inside = slab(1, CanvasPoint::new(-60.0, 0.0));
    inside.name_holder(frame.id);
    let mut beside = slab(2, CanvasPoint::new(160.0, 0.0));
    beside.name_holder(group.id);
    let mut editor = vector_editor(&[group, frame.clone(), inside.clone(), beside.clone()]);
    let at = on_screen(&editor, &beside);
    let of = |editor: &BeuiTest<CanvasRoot>, id: Uuid| {
        let all = entities(editor);
        all.iter().find(|held| held.id == id).unwrap().transform()
    };
    let was = of(&editor, inside.id);

    editor.click(at(160.0, 0.0));
    editor.key(Key::ArrowRight, Modifiers::SHIFT);
    assert_eq!(of(&editor, inside.id).center.x, was.center.x + 10.0);
    assert_eq!(of(&editor, inside.id).size, was.size);
    undo(&mut editor);

    editor.drag(at(220.0, 100.0), at(320.0, 200.0));
    assert!(of(&editor, frame.id).size.x > 220.0, "the frame grew");
    let (now, frame_now) = (of(&editor, inside.id), of(&editor, frame.id));
    assert_eq!(now.size, was.size, "a frame does not scale what it holds");
    let left = |frame: CanvasTransform| frame.center.x - frame.size.x * 0.5;
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    assert!(near(left(frame_now), left(frame.transform())));
    assert!(near(now.center.x, was.center.x));
    undo(&mut editor);

    editor.advance(std::time::Duration::from_secs(1));
    editor.drag(at(-160.0, -100.0), at(-260.0, -200.0));
    let (now, frame_now) = (of(&editor, inside.id), of(&editor, frame.id));
    let moved = left(frame_now) - left(frame.transform());
    assert!(moved < -90.0);
    assert!(near(now.center.x - was.center.x, moved), "it goes along");
}
