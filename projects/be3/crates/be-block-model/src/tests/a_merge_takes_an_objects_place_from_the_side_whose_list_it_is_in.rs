use super::*;

#[test]
fn a_merge_takes_an_objects_place_from_the_side_whose_list_it_is_in() {
    let (base, [tray, chest, cup]) = plane();
    let merge = |ours: Vec<Change>, theirs: Vec<Change>| {
        let (ours, theirs) = (after(&base, ours), after(&base, theirs));
        let (merged, conflicts) = Document::merge(&base, &ours, &theirs);
        (shown(&merged), conflicts)
    };
    let slide = || vec![slid(cup, ObjectId::ROOT, 50)];
    let carry = || vec![carried(cup, tray, 1)];
    let both = "tray@100[cup@1] box@200".to_owned();

    assert_eq!(merge(slide(), carry()), (both.clone(), 1));
    assert_eq!(merge(carry(), slide()), (both.clone(), 1));
    assert_eq!(merge(carry(), Vec::new()), (both.clone(), 0));
    assert_eq!(merge(carry(), vec![carried(cup, chest, 2)]), (both, 1));
    // The tray slid while the cup went on it: both hold.
    assert_eq!(
        merge(carry(), vec![slid(tray, ObjectId::ROOT, 150)]),
        ("tray@150[cup@1] box@200".to_owned(), 0)
    );
}
