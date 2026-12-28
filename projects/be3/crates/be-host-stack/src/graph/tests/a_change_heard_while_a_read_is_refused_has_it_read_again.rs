use super::*;

/// Access taken and given back while the tree, or the block, was being read: the refusal may be
/// from between the two.
#[test]
fn a_change_heard_while_a_read_is_refused_has_it_read_again() {
    let (entry, inside, block) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
    let in_tree = Node {
        entry: Some(entry),
        ..node(inside)
    };
    let known_of = Node {
        access: Access::KnowExists,
        ..node(block)
    };
    let mut graph = Graph::default();
    graph.want(
        Owner::Editor(1),
        vec![Query::Block(inside), Query::Block(block)],
    );
    graph.take_wanted();
    graph.listed([
        (Listing::Block(inside), vec![changed_at(in_tree, 5)], 5),
        (Listing::Block(block), vec![changed_at(known_of, 5)], 5),
    ]);
    let tree = (vec![(entry, 5)], Vec::new());
    let known = (vec![block], Vec::new());
    assert_eq!(graph.take_follows(), tree);
    assert_eq!(graph.take_known(), known);

    graph.roots();
    graph.follow_unread(entry, Unread::Refused);
    graph.known_unread(block, Unread::Refused);
    assert_eq!(graph.take_follows(), tree);
    assert_eq!(graph.take_known(), known);

    graph.follow_unread(entry, Unread::Refused);
    graph.known_unread(block, Unread::Refused);
    assert!(!graph.has_follows_to_take(), "once for the change");
    assert_eq!(graph.take_known(), (Vec::new(), Vec::new()));
}
