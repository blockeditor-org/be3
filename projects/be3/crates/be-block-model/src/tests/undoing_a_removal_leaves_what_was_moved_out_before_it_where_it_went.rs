use super::*;

#[test]
fn undoing_a_removal_leaves_what_was_moved_out_before_it_where_it_went() {
    let (plane, [tray, chest, cup]) = plane();
    let filled = after(&plane, [carried(chest, tray, 1), carried(cup, tray, 2)]);
    let removal = filled.removal(tray, &[]);
    let step = filled.step(&removal.clone().into()).expect("it removes");

    let mut undone = after(&filled, [carried(cup, ObjectId::ROOT, 7), removal]);
    undone.apply(&step.undo());

    assert_eq!(shown(&undone), "tray@100[box@1] cup@7");
}
