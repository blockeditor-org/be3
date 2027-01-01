use super::*;

#[test]
fn a_removal_of_what_is_as_expected_is_refused_once_something_deep_in_it_is_not() {
    let (plane, [tray, chest, cup]) = plane();
    let packed = after(&plane, [carried(tray, chest, 1)]);
    let Change::Remove { object, held } = packed.removal(chest, &[]) else {
        panic!("a removal removes");
    };
    let removal = Change::RemoveIf {
        object,
        expected: packed.tree().fields_of(chest).unwrap().clone(),
        held,
    };

    let gone = after(&packed, [removal.clone()]);
    let added = after(&packed, [carried(cup, tray, 2)]);

    assert_eq!(shown(&gone), "cup@5");
    assert_eq!(after(&added, [removal]), added);
}
