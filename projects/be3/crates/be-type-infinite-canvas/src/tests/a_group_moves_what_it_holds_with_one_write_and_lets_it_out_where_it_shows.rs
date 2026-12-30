use super::*;

/// Things put in a group stay where they show and where the topmost of them was in the order. A
/// move of the group is one write, whatever it holds, and Ungroup leaves everything where it is.
#[test]
fn a_group_moves_what_it_holds_with_one_write_and_lets_it_out_where_it_shows() {
    let (content, ids) = squares(4);
    let step = |content: &CanvasContent, edit: &Edit| content.step(edit).expect("it is undoable");

    let group = Uuid::new_v4();
    let put = InfiniteCanvasOperation::Group {
        id: group,
        ids: vec![ids[0], ids[2]],
    };
    let put = Canvas::edit_in(&content, &put);
    let held = edited(&content, [put.clone()]);
    assert_eq!(Canvas::ids(&held), [ids[1], group, ids[0], ids[2], ids[3]]);
    for id in &ids {
        assert_eq!(middle(&held, *id), middle(&content, *id));
    }
    let transform = found(&held, group).transform();
    assert_eq!(transform.center, CanvasPoint::new(20.0, 0.0));
    assert_eq!(transform.size, CanvasPoint::new(50.0, 10.0));
    let back = edited(&held, held.revert(&step(&content, &put)));
    assert_eq!(back.root(), content.root(), "undone, all is as it was");

    let shift = moving(&held, group, 5.0, 7.0);
    assert_eq!(shift.0.len(), 1);
    let shifted = edited(&held, [shift]);
    assert_eq!(middle(&shifted, ids[0]), (5.0, 7.0));
    assert_eq!(middle(&shifted, ids[2]), (45.0, 7.0));
    assert_eq!(middle(&shifted, ids[1]), (20.0, 0.0));

    let out = canvas_run(
        &shifted,
        InfiniteCanvasOperation::Ungroup { ids: vec![group] },
    );
    assert_eq!(Canvas::ids(&out), [ids[1], ids[0], ids[2], ids[3]]);
    assert_eq!(middle(&out, ids[0]), (5.0, 7.0));
    assert_eq!(middle(&out, ids[2]), (45.0, 7.0));
}
