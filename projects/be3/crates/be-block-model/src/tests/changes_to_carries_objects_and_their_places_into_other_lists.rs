use super::*;

#[test]
fn changes_to_carries_objects_and_their_places_into_other_lists() {
    let (plane, [tray, chest, cup]) = plane();
    let wanted = after(
        &plane,
        [
            carried(chest, tray, 1),
            carried(cup, chest, 2),
            slid(tray, ObjectId::ROOT, 90),
        ],
    );

    let mut there = plane.clone();
    there.apply(&Edit(plane.changes_to(&wanted)));
    let mut back = there.clone();
    back.apply(&Edit(there.changes_to(&plane)));

    assert_eq!(shown(&there), "tray@90[box@1[cup@2]]");
    assert_eq!(shown(&back), shown(&plane));
}
