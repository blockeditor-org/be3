use super::*;

/// What someone made of a conflict on another branch is what the change is from then on, back on
/// its own branch too, where nothing conflicts with it.
#[test]
fn a_conflict_resolved_on_another_branch_is_so_on_its_own() {
    let vault = vault();
    let note = Uuid::from_u128(2);
    let own = tree([
        (ROOT, entry(None, manifest(&vault, "root"))),
        (note, entry(Some(ROOT), manifest(&vault, "note"))),
    ]);
    let [mut changed, mut other] = [own.clone(), own.clone()];
    write(&vault, &mut changed, note, "changed");
    write(&vault, &mut other, note, "elsewhere");
    let mut there = switched(&vault, &own, &changed, &other);
    assert_eq!(kinds(&there), vec![(note, ConflictKind::Content)]);

    write(&vault, &mut there, note, "sorted out by hand");
    assert!(there.resolve(note, None));
    let back = switched(&vault, &other, &there, &own);
    write(&vault, &mut changed, note, "sorted out by hand");
    assert_eq!(plain(&back), changed);
    assert_eq!(plain(&switched(&vault, &own, &back, &other)), plain(&there));
}
