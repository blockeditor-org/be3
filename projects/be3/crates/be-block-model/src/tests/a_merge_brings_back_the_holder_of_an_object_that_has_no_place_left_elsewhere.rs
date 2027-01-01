use super::*;

#[test]
fn a_merge_brings_back_the_holder_of_an_object_that_has_no_place_left_elsewhere() {
    let (plane, [tray, chest, cup]) = plane();
    let base = after(&plane, [carried(cup, tray, 1)]);
    let ours = after(&base, [carried(cup, chest, 2)]);
    let theirs = after(&base, [base.removal(tray, &[]), base.removal(chest, &[])]);

    let (one, conflicts) = Document::merge(&base, &ours, &theirs);
    let (other, _) = Document::merge(&base, &theirs, &ours);

    assert!(conflicts >= 1);
    assert_eq!(shown(&one), "box@200[cup@2]");
    assert_eq!(shown(&other), "box@200[cup@2]");
}
