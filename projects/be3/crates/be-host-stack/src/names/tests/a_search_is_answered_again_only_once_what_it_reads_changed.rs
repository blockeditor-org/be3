use super::*;
use crate::graph::{Listing, Node, Owner, Query};

fn block(id: u128, parent: BlockParent) -> Node {
    Node {
        id: Uuid::from_u128(id),
        content_type: NOTE,
        author: None,
        parent: Some(parent),
        access: be_block_graph::Access::Edit,
        references: None,
        metadata: be_block_content::BlockMetadata::default(),
        head: None,
        locked: false,
        held: true,
        unplaced: None,
        sets_access: false,
        owner_only: false,
        size: 0,
        tree_size: 0,
        changed: 0,
        entry: None,
        unread: 0,
    }
}

/// Every edit of a block moves the graph and the summaries this device keeps. A search is run again
/// only for what it reads of them: names, where blocks lie, and whether what they lie in holds
/// them.
#[test]
fn a_search_is_answered_again_only_once_what_it_reads_changed() {
    let mut shared = Shared::default();
    let asked = SearchAsk {
        text: "note".to_owned(),
        within: None,
        types: Vec::new(),
    };
    shared.search.want(Owner::Host, vec![asked]);
    let (folder, inside) = (Uuid::from_u128(1), Uuid::from_u128(2));
    shared.graph.want(
        Owner::Host,
        vec![Query::Block(folder), Query::Block(inside)],
    );
    let beneath = BlockParent::Block(folder);
    for node in [block(1, BlockParent::Root), block(2, beneath)] {
        shared
            .graph
            .listed([(Listing::Block(node.id), vec![node], 1)]);
    }
    put(&mut shared.names, 1, None, "Folder");
    put(&mut shared.names, 2, Some(1), "Note");
    let answered = named_at(&shared);
    assert!(answered.is_some());

    let revision = shared.graph.revision;
    let edited = be_block_commit::CommitId::from_hash(be_lib_parts::Hash::of(b"edited"));
    shared.graph.set_head(inside, Some(edited));
    assert_ne!(
        shared.graph.revision, revision,
        "the graph heard of the edit"
    );
    put(&mut shared.names, 2, Some(1), "Note");
    assert_eq!(named_at(&shared), answered, "which is nothing to a search");

    shared.graph.refer(folder, Vec::new());
    let let_go = named_at(&shared);
    assert_ne!(
        let_go, answered,
        "a folder that lets go of a block deletes it"
    );
    put(&mut shared.names, 2, Some(1), "Notes");
    assert_ne!(
        named_at(&shared),
        let_go,
        "a block renamed is found by another name"
    );
}
