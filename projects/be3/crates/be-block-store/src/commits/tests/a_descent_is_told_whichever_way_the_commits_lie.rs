use super::*;

fn chain(store: &CommitStore<MemoryStore>, from: CommitId, length: usize, time: i64) -> CommitId {
    (0..length).fold(from, |parent, step| {
        let text = format!("{time} {step}\n");
        commit(store, &text, time + step as i64, Some(parent))
    })
}

#[test]
fn a_descent_is_told_whichever_way_the_commits_lie() {
    let store = store();
    let root = commit(&store, "a\n", 1_000, None);
    let shared = chain(&store, root, 10, 2_000);
    let ours = chain(&store, shared, 2, 3_000);
    let first = chain(&store, shared, 1, 4_000);
    let theirs = chain(&store, first, 4, 4_500);
    let merge = Commit::new(store.get(ours).unwrap().manifest, AUTHOR, 5_000)
        .with_parents(vec![ours, theirs])
        .with_kind(CommitKind::Merge);
    let merged = store.put(KEY, &merge).unwrap();
    // A shorter way back to `shared` than through `theirs`.
    let around = Commit::new(store.get(ours).unwrap().manifest, AUTHOR, 6_000)
        .with_parents(vec![shared, theirs])
        .with_kind(CommitKind::Merge);
    let around = store.put(KEY, &around).unwrap();
    for (descendant, ancestor, expected) in [
        (ours, ours, Descent::Yes),
        (ours, shared, Descent::Yes),
        (ours, root, Descent::Yes),
        (merged, theirs, Descent::Yes),
        (merged, shared, Descent::Yes),
        (around, first, Descent::Yes),
        (shared, ours, Descent::No),
        (root, ours, Descent::No),
        (ours, theirs, Descent::No),
        (theirs, ours, Descent::No),
        (theirs, merged, Descent::No),
        (around, ours, Descent::No),
    ] {
        let told = store.is_ancestor(ancestor, descendant).unwrap();
        assert_eq!(told, expected, "{descendant:?} from {ancestor:?}");
    }
}
