use super::*;

/// A change made on one branch and taken to another, where every part of it conflicts, says the
/// same again once taken back, with what was done on the other meanwhile.
#[test]
fn a_change_that_conflicted_on_another_branch_is_plain_again_on_its_own() {
    let vault = vault();
    let ids = [2, 3, 4, 5].map(Uuid::from_u128);
    let [folder, inside, both, deleted] = ids;
    let own = tree([
        (ROOT, entry(None, manifest(&vault, "root"))),
        (folder, entry(Some(ROOT), manifest(&vault, "folder"))),
        (inside, entry(Some(folder), manifest(&vault, "inside"))),
        (both, entry(Some(ROOT), manifest(&vault, "both"))),
        (deleted, entry(Some(ROOT), manifest(&vault, "deleted"))),
    ]);
    let mut changed = own.clone();
    for block in [inside, both] {
        changed.entries.get_mut(&block).unwrap().content = Some(manifest(&vault, "changed"));
    }
    changed.entries.remove(&deleted);
    let mut other = own.clone();
    other.entries.remove(&folder);
    other.entries.remove(&inside);
    for block in [both, deleted] {
        other.entries.get_mut(&block).unwrap().content = Some(manifest(&vault, "elsewhere"));
    }

    let mut plan = merge(&own, &changed, &other);
    for merge in std::mem::take(&mut plan.contents) {
        let marked = Some(manifest(&vault, "changed / elsewhere"));
        plan.tree.entries.get_mut(&merge.block).unwrap().content = marked;
        plan.tree.conflicts.insert(merge.block, merge.sides);
    }
    let mut there = plan.into_tree();
    assert_eq!(there.conflicts.len(), 3);
    assert_eq!(there.entries[&inside].parent, Some(ROOT));

    assert_eq!(merge(&other, &there, &own).into_tree(), changed);

    let more = Some(manifest(&vault, "changed, and more"));
    there.entries.get_mut(&inside).unwrap().content = more.clone();
    changed.entries.get_mut(&inside).unwrap().content = more;
    assert_eq!(merge(&other, &there, &own).into_tree(), changed);
}
