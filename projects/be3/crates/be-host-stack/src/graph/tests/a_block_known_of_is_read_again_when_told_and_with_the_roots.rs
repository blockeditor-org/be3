use super::*;

#[test]
fn a_block_known_of_is_read_again_when_told_and_with_the_roots() {
    let block = Uuid::from_u128(1);
    let known_of = |access| Node {
        access,
        ..node(block)
    };
    let mut graph = Graph::default();
    graph.want(Owner::Editor(1), vec![Query::Block(block)]);
    graph.take_wanted();
    graph.listed([(
        Listing::Block(block),
        vec![changed_at(known_of(Access::KnowExists), 1)],
        1,
    )]);
    assert_eq!(graph.take_known(), (vec![block], Vec::new()));
    assert_eq!(graph.take_known(), (Vec::new(), Vec::new()), "asked once");

    graph.known_changed(block);
    assert_eq!(graph.take_known(), (vec![block], Vec::new()));
    graph.roots();
    assert_eq!(graph.take_known(), (vec![block], Vec::new()));

    graph.known_unanswered(block);
    assert_eq!(graph.take_known(), (Vec::new(), Vec::new()));
    assert!(graph.asks_again());
    graph.ask_again(false);
    assert_eq!(graph.take_known(), (vec![block], Vec::new()));
    assert!(!graph.asks_again());

    graph.put(changed_at(known_of(Access::View), 2), 2);
    assert_eq!(graph.take_known(), (Vec::new(), vec![block]));
    graph.known_changed(block);
    assert_eq!(
        graph.take_known(),
        (Vec::new(), Vec::new()),
        "its tree tells of one that may be viewed"
    );
}
