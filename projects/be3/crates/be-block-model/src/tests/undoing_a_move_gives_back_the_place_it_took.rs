use super::*;

#[test]
fn undoing_a_move_gives_back_the_place_it_took() {
    let (plane, [tray, _, cup]) = plane();
    let carry = carried(cup, tray, 1).into();
    let step = plane.step(&carry).expect("it moves");
    let mut moved = plane.clone();
    moved.apply(&carry);
    let mut touched = Vec::new();

    let mut undone = moved.clone();
    undone.apply_touching(&step.undo(), &mut touched);
    assert_eq!(shown(&undone), shown(&plane));
    assert!(touched.contains(&Touched::Field(cup, Thing::AT.index())));

    undone.apply(&step.redo());
    assert_eq!(shown(&undone), shown(&moved));
}
