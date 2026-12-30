use super::*;

#[test]
fn a_place_set_for_a_list_the_object_left_changes_nothing() {
    let (plane, [tray, _, cup]) = plane();
    let slide = slid(cup, ObjectId::ROOT, 50);
    let step = plane.step(&slide.clone().into()).expect("it moves");

    let left = after(&plane, [carried(cup, tray, 1), slide.clone()]);
    let mut undone = after(&plane, [slide, carried(cup, tray, 50)]);
    undone.apply(&step.undo());

    assert_eq!(shown(&left), "tray@100[cup@1] box@200");
    assert_eq!(shown(&undone), "tray@100[cup@50] box@200");
}
