use super::*;

/// A change made on one branch and taken to another, where every part of it conflicts, says the
/// same again once taken back, with what was done on the other meanwhile.
#[test]
fn a_change_that_conflicted_on_another_branch_is_plain_again_on_its_own() {
    let vault = vault();
    let [folder, inside, both, deleted] = [2, 3, 4, 5].map(Uuid::from_u128);
    let own = tree([
        (ROOT, entry(None, manifest(&vault, "root"))),
        (folder, entry(Some(ROOT), manifest(&vault, "folder"))),
        (inside, entry(Some(folder), manifest(&vault, "inside\n\n"))),
        (both, entry(Some(ROOT), manifest(&vault, "both"))),
        (deleted, entry(Some(ROOT), manifest(&vault, "deleted"))),
    ]);
    let mut changed = own.clone();
    write(&vault, &mut changed, inside, "changed\n\n");
    write(&vault, &mut changed, both, "changed");
    changed.entries.remove(&deleted);
    let mut other = own.clone();
    other.entries.remove(&folder);
    other.entries.remove(&inside);
    write(&vault, &mut other, both, "elsewhere");
    write(&vault, &mut other, deleted, "elsewhere");

    let mut there = switched(&vault, &own, &changed, &other);
    assert_eq!(there.conflicts.len(), 3);
    assert_eq!(there.entries[&inside].parent, Some(ROOT));

    assert_eq!(plain(&switched(&vault, &other, &there, &own)), changed);

    write(&vault, &mut there, inside, "changed\n\nand more");
    write(&vault, &mut changed, inside, "changed\n\nand more");
    assert_eq!(plain(&switched(&vault, &other, &there, &own)), changed);
    there.entries.remove(&both);
    there.conflicts.remove(&both);
    changed.entries.remove(&both);
    assert_eq!(plain(&switched(&vault, &other, &there, &own)), changed);
}
