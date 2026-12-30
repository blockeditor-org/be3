use super::*;

#[test]
fn a_merge_leaves_an_object_carried_onto_what_the_other_side_removed_where_it_was() {
    let (base, [tray, _, cup]) = plane();
    let ours = after(&base, [carried(cup, tray, 1)]);
    let theirs = after(
        &base,
        [slid(cup, ObjectId::ROOT, 50), base.removal(tray, &[])],
    );

    let (one, _) = Document::merge(&base, &ours, &theirs);
    let (other, _) = Document::merge(&base, &theirs, &ours);

    assert_eq!(shown(&one), "box@200 cup@50");
    assert_eq!(shown(&other), "box@200 cup@50");
}
