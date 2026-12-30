use super::*;

/// Those of what it is drawn in alone: a group as one, and nothing locked.
#[test]
fn a_new_frame_takes_in_what_lies_wholly_within_it() {
    let small = |id, x, y| {
        let mut small = slab(id, CanvasPoint::default());
        small.set_size(CanvasPoint::new(30.0, 30.0));
        small.center_at(CanvasPoint::new(x, y));
        small
    };
    let mut group = group();
    group.id = Uuid::from_u128(20);
    let around = frame(
        30,
        CanvasPoint::new(0.0, 0.0),
        CanvasPoint::new(380.0, 260.0),
    );
    let first = small(1, -60.0, -40.0);
    let crossing = small(2, 100.0, 0.0);
    let mut members = [small(3, 0.0, 0.0), small(4, 40.0, 0.0)];
    for member in &mut members {
        member.name_holder(group.id);
    }
    let mut locked = small(5, 0.0, 50.0);
    locked.locked = true;
    let last = small(6, -60.0, 40.0);
    let deeper = small(7, 60.0, 60.0);
    let mut canvas = vec![
        around.clone(),
        deeper.clone(),
        first.clone(),
        crossing.clone(),
    ];
    canvas.push(group.clone());
    canvas.extend(members.clone());
    canvas.extend([locked.clone(), last.clone()]);
    for entity in &mut canvas {
        let outer = ![around.id, deeper.id, members[0].id, members[1].id].contains(&entity.id);
        if outer {
            entity.name_holder(around.id);
        }
    }
    let mut editor = vector_editor(&canvas);
    let before = entities(&editor);
    let at = on_screen(&editor, &first);

    editor.click("infinite-canvas.dock.tool.Frame");
    editor.drag(at(-100.0, -100.0), at(100.0, 100.0));
    let framed = entities(&editor);
    let frame = framed
        .iter()
        .find(|held| held.is_frame() && held.id != around.id);
    let frame = frame.expect("a frame was drawn").clone();
    assert_eq!(frame.holder(), Some(around.id));
    let inside: Vec<Uuid> = (framed.iter())
        .filter(|held| held.holder() == Some(frame.id))
        .map(|held| held.id)
        .collect();
    assert_eq!(inside, [first.id, group.id, last.id]);
    assert_eq!(
        holders(&editor, [members[0].id, crossing.id, locked.id, deeper.id]),
        [Some(group.id), Some(around.id), Some(around.id), None]
    );
    let place = |id| framed.iter().position(|held| held.id == id);
    assert!(
        place(frame.id) < place(crossing.id),
        "what lay over the lowest of them still does"
    );
    for held in &before {
        let now = framed.iter().find(|now| now.id == held.id).unwrap();
        assert_eq!(now.transform(), held.transform());
    }

    undo(&mut editor);
    assert_eq!(
        entities(&editor),
        before,
        "one step, everything in its old order"
    );
}
