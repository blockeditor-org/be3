use super::*;

/// What a change does that the branch it goes to has done already shows there as no change, and is
/// one again on its own branch, with what was typed meanwhile.
#[test]
fn a_change_already_on_another_branch_is_still_one_on_its_own() {
    let vault = vault();
    let [note, deleted] = [2, 3].map(Uuid::from_u128);
    let own = tree([
        (ROOT, entry(None, manifest(&vault, "root"))),
        (note, entry(Some(ROOT), manifest(&vault, "one\ntwo\nthree"))),
        (deleted, entry(Some(ROOT), manifest(&vault, "deleted"))),
    ]);
    let mut changed = own.clone();
    changed.entries.remove(&deleted);
    write(&vault, &mut changed, note, "1\ntwo\nthree");

    let mut there = switched(&vault, &own, &changed, &changed);
    assert_eq!(plain(&there), changed);
    assert_eq!(plain(&switched(&vault, &changed, &there, &own)), changed);

    write(&vault, &mut there, note, "1\ntwo\n3");
    let back = switched(&vault, &changed, &there, &own);
    write(&vault, &mut changed, note, "1\ntwo\n3");
    assert_eq!(plain(&back), changed);
}
