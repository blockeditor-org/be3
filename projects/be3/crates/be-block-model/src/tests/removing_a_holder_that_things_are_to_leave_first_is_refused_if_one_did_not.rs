use super::*;

/// The cup is in the box, which is to leave the tray: what a thing that leaves holds goes along.
#[test]
fn removing_a_holder_that_things_are_to_leave_first_is_refused_if_one_did_not() {
    let (plane, [tray, chest, cup]) = plane();
    let filled = after(&plane, [carried(chest, tray, 1), carried(cup, chest, 2)]);
    let onto_table = carried(chest, ObjectId::ROOT, 7);
    let emptied = [onto_table, filled.removal(tray, &[chest])];
    assert_eq!(shown(&after(&filled, emptied.clone())), "box@7[cup@2]");

    // A box does not go into what it holds.
    let [_, removal] = emptied;
    let refused = carried(chest, cup, 3);
    let stays = after(&filled, [refused, removal]);
    assert_eq!(shown(&stays), "tray@100[box@1[cup@2]]");
}
