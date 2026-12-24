use super::*;

/// What a page takes in when a block joins a listing it holds.
#[test]
fn a_child_added_to_a_large_listing_changes_what_holds_that_child_alone() {
    let children = Listing::Children(BlockParent::Root);
    let mut graph = Graph::default();
    listed(
        &mut graph,
        (1..=1_000).map(Uuid::from_u128).map(node).collect(),
        1,
    );
    let mut page = graph.listings.clone();
    let shown = graph.listings.clone();

    let added = Uuid::from_u128(5_000);
    graph.put(changed_at(node(added), 2), 2);
    let delta = Diff::diff(&shown, &graph.listings).expect("a block joined a listing");
    page.changed = 0;
    page.apply(delta);

    assert!(page.holding(added).any(|listing| listing == children));
    assert_eq!(page.changed, 1);
}
