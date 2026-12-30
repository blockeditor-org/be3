use super::*;

/// Text showing both sides of a conflict that someone has since edited is theirs: taking the
/// change to a branch again merges what they made of it, and drops none of it.
#[test]
fn what_was_made_of_a_conflicts_text_stays_as_its_change_moves_on() {
    let vault = vault();
    let note = Uuid::from_u128(2);
    let own = tree([
        (ROOT, entry(None, manifest(&vault, "root"))),
        (note, entry(Some(ROOT), manifest(&vault, "note"))),
    ]);
    let [mut changed, mut other] = [own.clone(), own.clone()];
    changed.entries.get_mut(&note).unwrap().content = Some(manifest(&vault, "changed"));
    other.entries.get_mut(&note).unwrap().content = Some(manifest(&vault, "elsewhere"));
    let mut plan = merge(&own, &changed, &other);
    let sides = plan.contents.remove(0).sides;
    plan.tree.conflicts.insert(note, sides);
    let marked = Some(manifest(&vault, "changed / elsewhere"));
    plan.tree.entries.get_mut(&note).unwrap().content = marked;
    let mut there = plan.into_tree();
    let sorted = Some(manifest(&vault, "sorted out by hand"));
    there.entries.get_mut(&note).unwrap().content = sorted.clone();

    let plan = merge(&other, &there, &own);

    let sides = &plan.contents[0].sides;
    assert_eq!(sides.ours.as_ref().unwrap().content, sorted);
    assert_eq!(kinds(&plan.tree), vec![(note, ConflictKind::Content)]);
}
