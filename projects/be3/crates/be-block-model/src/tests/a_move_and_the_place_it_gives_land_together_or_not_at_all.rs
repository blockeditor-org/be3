use super::*;

#[test]
fn a_move_and_the_place_it_gives_land_together_or_not_at_all() {
    let (plane, [tray, chest, cup]) = plane();

    let gone = after(&plane, [plane.removal(tray, &[]), carried(cup, tray, 1)]);
    let twice = after(&plane, [carried(cup, tray, 1), carried(cup, chest, 2)]);
    let again = after(&plane, [carried(cup, tray, 1), carried(cup, tray, 2)]);
    let around = after(&plane, [carried(tray, chest, 1), carried(chest, tray, 2)]);

    assert_eq!(shown(&gone), "box@200 cup@5");
    assert_eq!(shown(&twice), "tray@100 box@200[cup@2]");
    assert_eq!(shown(&again), "tray@100[cup@1] box@200");
    assert_eq!(shown(&around), "box@200[tray@1] cup@5");
}
