use super::*;

#[test]
fn what_two_sides_nest_too_deep_together_merges_to_what_loads() {
    let half = DEEPEST_OBJECTS / 2 + 1;
    let (mut base, first) = chain(half, "first");
    let (_, others) = chain(half, "second");
    let mut parent = ObjectId::ROOT;
    for id in &others {
        let insert = Node::CHILDREN.insert_as(*id, parent, Anchor::End, &Node::default());
        base.apply(&insert.into());
        parent = *id;
    }
    let (leaf, insert) = Node::CHILDREN.insert(ObjectId::ROOT, Anchor::End, &Node::default());
    base.apply(&insert.into());
    // Ours puts the second chain under the leaf, theirs the leaf under the first chain's end.
    let mut ours = base.clone();
    ours.apply(
        &Node::CHILDREN
            .move_into(leaf, Anchor::End, others[0])
            .into(),
    );
    let mut theirs = base.clone();
    let end = *first.last().expect("there are nodes");
    theirs.apply(&Node::CHILDREN.move_into(end, Anchor::End, leaf).into());
    assert!(ours != base && theirs != base);

    let (merged, conflicts) = Document::merge(&base, &ours, &theirs);
    assert!(conflicts > 0);
    assert_eq!(count(&merged.root()), 2 * half + 1, "nothing is lost");
    loads(&merged);
    let (other, _) = Document::merge(&base, &theirs, &ours);
    assert_eq!(count(&other.root()), 2 * half + 1);
    loads(&other);
}
