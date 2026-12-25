use super::*;

/// Nothing watches a query that lists the block any more, so what was heard of it last is in the
/// answers kept of those let go, among older ones.
#[test]
fn a_refused_name_goes_back_to_the_one_heard_last() {
    let graph = GraphState::default();
    let id = Uuid::from_u128(1);
    let named = |name: &str| {
        let mut block = BlockInfo::new(id, Uuid::nil(), BlockParent::Root);
        block.set_name(name);
        block
    };
    for (query, name) in [
        (BlockQuery::Roots, "First"),
        (BlockQuery::Shared, "Second"),
        (BlockQuery::Block(id), "Third"),
    ] {
        let watch = graph.watch(query);
        graph.set_result(query, vec![named(name)]);
        drop(watch);
        graph.let_go();
    }
    graph.know(named("Refused"));
    graph.refused(id);
    let name = graph.known(id).and_then(|block| block.name());
    assert_eq!(name.as_deref(), Some("Third"));
}
