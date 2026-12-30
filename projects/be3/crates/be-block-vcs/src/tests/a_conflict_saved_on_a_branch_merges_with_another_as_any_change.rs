use super::*;

/// A conflict saved on a branch is a part of what that holds: a checkout with it that goes where
/// the note is as it was before keeps both sides.
#[test]
fn a_conflict_saved_on_a_branch_merges_with_another_as_any_change() {
    let vault = vault();
    let note = Uuid::from_u128(2);
    let before = tree([
        (ROOT, entry(None, manifest(&vault, "root"))),
        (note, entry(Some(ROOT), manifest(&vault, "note"))),
    ]);
    let [mut ours, mut theirs] = [before.clone(), before.clone()];
    write(&vault, &mut ours, note, "ours");
    write(&vault, &mut theirs, note, "theirs");
    let saved = filled(&vault, merge(&before, &ours, &theirs));

    let combined = filled(&vault, merge(&theirs, &theirs, &saved));
    assert_eq!(
        lines(&vault, combined.entries[&note].content.as_ref().unwrap()),
        ["ours / theirs"]
    );
    let there = switched(&vault, &theirs, &combined, &before);

    let text = lines(&vault, there.entries[&note].content.as_ref().unwrap());
    assert!(text[0].contains("ours / theirs"), "{text:?}");
    assert_eq!(kinds(&there), vec![(note, ConflictKind::Content)]);
}
