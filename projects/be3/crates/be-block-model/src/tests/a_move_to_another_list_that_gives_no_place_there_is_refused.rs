use super::*;

#[test]
fn a_move_to_another_list_that_gives_no_place_there_is_refused() {
    let (plane, [tray, _, cup]) = plane();

    let untold = Thing::INSIDE.move_into(tray, Anchor::End, cup);
    let raised = Thing::INSIDE.move_into(ObjectId::ROOT, Anchor::Start, cup);

    assert_eq!(after(&plane, [untold]), plane);
    assert_eq!(
        shown(&after(&plane, [raised.clone()])),
        "cup@5 tray@100 box@200"
    );
    let carried_first = after(&plane, [carried(cup, tray, 1), raised]);
    assert_eq!(shown(&carried_first), "tray@100[cup@1] box@200");
}
