use super::*;

#[test]
fn undoing_the_insert_of_a_holder_leaves_it_once_someone_put_something_in_it() {
    let (plane, [_, _, cup]) = plane();
    let (bag, insert) = Thing::INSIDE.insert(ObjectId::ROOT, Anchor::End, &Thing::default());
    let step = plane.step(&insert.clone().into()).expect("it inserts");
    let mut empty = after(&plane, [insert]);
    let mut filled = after(&empty, [carried(cup, bag, 1)]);

    empty.apply(&step.undo());
    filled.apply(&step.undo());

    assert_eq!(shown(&empty), shown(&plane));
    assert_eq!(shown(&filled), "tray@100 box@200 @0[cup@1]");
}
