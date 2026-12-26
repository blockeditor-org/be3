use super::*;

#[test]
fn objects_nest_only_as_deep_as_a_document_loads() {
    let long = "a".repeat(40_000);
    let (deepest, ids) = chain(DEEPEST_OBJECTS, &long);
    assert_eq!(count(&deepest.root()), DEEPEST_OBJECTS);
    loads(&deepest);
    let innermost = *ids.last().expect("there are nodes");

    let (_, insert) = Node::CHILDREN.insert(innermost, Anchor::End, &Node::default());
    assert!(deepest.step(&insert.clone().into()).is_none());
    let mut refused = deepest.clone();
    refused.apply(&insert.into());
    assert_eq!(refused, deepest);

    // Two halves, each moved under the other's innermost or into one another only as far as
    // both fit.
    let (mut halves, first) = chain(DEEPEST_OBJECTS / 2, "first");
    let mut parent = ObjectId::ROOT;
    let mut second = Vec::new();
    for _ in 0..=DEEPEST_OBJECTS / 2 {
        let (id, insert) = Node::CHILDREN.insert(parent, Anchor::End, &Node::default());
        halves.apply(&insert.into());
        second.push(id);
        parent = id;
    }
    let into = |document: &Document<Node>, object, owner| {
        let mut moved = document.clone();
        moved.apply(&Node::CHILDREN.move_into(owner, Anchor::End, object).into());
        moved
    };
    let end = *first.last().expect("there are nodes");
    assert_eq!(into(&halves, second[0], end), halves, "one level too deep");
    let fits = into(&halves, second[1], end);
    assert_ne!(fits, halves);
    loads(&fits);
}
