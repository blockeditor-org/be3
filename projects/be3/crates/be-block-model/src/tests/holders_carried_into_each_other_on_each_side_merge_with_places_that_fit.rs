use super::*;

#[test]
fn holders_carried_into_each_other_on_each_side_merge_with_places_that_fit() {
    let (base, [tray, chest, _]) = plane();
    let ours = after(&base, [carried(chest, tray, 1)]);
    let theirs = after(&base, [carried(tray, chest, 2)]);

    let (merged, conflicts) = Document::merge(&base, &ours, &theirs);

    assert!(conflicts >= 1);
    let shown = shown(&merged);
    assert!(
        ["tray@100[box@1] cup@5", "box@200[tray@2] cup@5"].contains(&&*shown),
        "{shown}"
    );
}
