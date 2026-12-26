use super::*;

/// A listing the server has yet to answer for the first time holds what this device kept of it
/// meanwhile, as it would offline: queries answer from it and nothing waits on the server for
/// it, so a connection that went silent (noticed only once it is declared lost) holds up none of
/// what the device keeps. The server's answer replaces it, and once the server answered, what
/// the device kept no longer answers for it.
#[test]
fn a_listing_the_server_has_yet_to_answer_shows_what_the_device_kept() {
    let folder = Uuid::from_u128(1);
    let kept = Uuid::from_u128(2);
    let gone = Uuid::from_u128(3);
    let mut graph = Graph::default();
    graph.want(Owner::Host, vec![Query::Block(folder)]);
    let listing = Listing::Block(folder);
    assert!(graph.unanswered(listing));
    assert!(!graph.ready(Query::Block(folder)));
    assert_eq!(graph.take_wanted(), vec![listing]);

    graph.kept([(listing, vec![node(folder)], 1)]);
    assert!(graph.get(folder).is_some(), "what the device kept is held");
    assert!(graph.ready(Query::Block(folder)), "and answers for it");
    assert!(!graph.unanswered(listing), "taken once");
    assert!(
        !graph.loading(),
        "nothing waits on the server for what shows it"
    );
    assert!(graph.refreshing(), "the server's answer is still awaited");
    assert_eq!(
        graph.take_wanted(),
        Vec::new(),
        "its request is still under way"
    );

    let children = Listing::Children(BlockParent::Block(folder));
    let child = |id| Node {
        parent: Some(BlockParent::Block(folder)),
        ..node(id)
    };
    graph.want(Owner::Host, vec![Query::Children(folder)]);
    assert_eq!(graph.take_wanted(), vec![children]);
    graph.kept([(children, vec![child(kept), child(gone)], 1)]);
    assert!(graph.ready(Query::Children(folder)));
    assert!(graph.get(gone).is_some());

    // The server answers: its word replaces what the device kept.
    graph.listed([(children, vec![changed_at(child(kept), 2)], 2)]);
    assert!(graph.get(gone).is_none(), "gone from the server, gone here");
    assert!(graph.get(kept).is_some());
    graph.listed([(listing, vec![changed_at(node(folder), 2)], 2)]);
    assert!(!graph.refreshing());

    // Answered once, what the device kept no longer answers for it.
    graph.relist(children);
    assert_eq!(graph.take_wanted(), vec![children]);
    assert!(!graph.unanswered(children));
    graph.kept([(children, vec![child(gone)], 3)]);
    assert!(graph.get(gone).is_none());
}
