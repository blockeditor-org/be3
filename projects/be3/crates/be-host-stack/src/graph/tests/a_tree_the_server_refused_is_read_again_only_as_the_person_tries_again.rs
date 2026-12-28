use super::*;

/// A tree past those a connection may follow would be refused for ever, unlike one the server only
/// did not answer.
#[test]
fn a_tree_the_server_refused_is_read_again_only_as_the_person_tries_again() {
    let (entry, inside) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let mut graph = Graph::default();
    graph.want(Owner::Editor(1), vec![Query::Block(inside)]);
    graph.take_wanted();
    let listed = Node {
        entry: Some(entry),
        ..node(inside)
    };
    graph.listed([(Listing::Block(inside), vec![changed_at(listed, 3)], 5)]);
    let read = (vec![(entry, 5)], Vec::new());
    assert_eq!(graph.take_follows(), read);

    graph.follow_unread(entry, Unread::Unanswered);
    assert!(graph.asks_again());
    graph.ask_again(false);
    assert_eq!(graph.take_follows(), read);

    graph.follow_unread(entry, Unread::Refused);
    assert!(!graph.asks_again());
    graph.ask_again(false);
    assert!(!graph.has_follows_to_take());
    graph.ask_again(true);
    assert_eq!(graph.take_follows(), read);
}
