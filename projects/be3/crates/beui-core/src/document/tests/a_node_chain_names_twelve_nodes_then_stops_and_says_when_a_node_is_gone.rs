use super::*;

/// A paint check's panic names the node it means and the nodes it is in, nearest first: twelve
/// of them, then an ellipsis for the rest; a node no longer in the document is said to be gone.
#[test]
fn a_node_chain_names_twelve_nodes_then_stops_and_says_when_a_node_is_gone() {
    let mut document = Document::new();
    let mut inner = document.create_frame();
    let innermost = inner.id();
    for _ in 0..13 {
        let outer = document.create_frame();
        document.set_frame_child(outer, Some(inner.id()));
        inner = outer;
    }
    let chain = document.node_chain(innermost);
    let named: Vec<&str> = chain.split(" in ").collect();
    assert_eq!(named.len(), 13, "twelve nodes and the ellipsis: {chain}");
    assert!(named[..12].iter().all(|node| *node == "frame"), "{chain}");
    assert_eq!(named[12], "…");

    let gone = document.create_frame().id();
    document.remove_node(gone);
    assert_eq!(
        document.node_chain(gone),
        "a node no longer in the document"
    );
}
