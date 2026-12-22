use super::*;
use be_block_graph::BlockParent;

/// What the server answers to a block's creation is what a listing of its folder would say of it,
/// so a shown folder is not read whole again for each block made in it, one at a time or together.
#[test]
fn a_folder_is_not_listed_again_for_the_blocks_made_in_it() {
    let harness = Harness::relayed();
    harness.connect();
    let make = |content_type, parent, name: &str| {
        let block = Uuid::new_v4();
        create(
            block,
            content_type,
            parent,
            be_block_content::BlockMetadata::named(name),
            None,
            false,
        );
        block
    };
    let folder = make(
        be_type_workspace::WorkspaceContent::CONTENT_TYPE,
        BlockParent::Root,
        "Folder",
    );
    let inside = |name| {
        make(
            CounterContent::CONTENT_TYPE,
            BlockParent::Block(folder),
            name,
        )
    };
    flush_and_send();
    ask_for(vec![Query::Children(folder)]);
    let listed = harness.relay().count(move |method, args| {
        method == be_block_protocol::server::__args::SERVER_READ
            && be_wasm_ops::wire::decode::<
                be_wasm_ops::wire::Schema,
                be_block_protocol::server::__args::ServerReadArgs,
            >(args)
            .is_some_and(|asked| {
                matches!(asked.query, be_block_protocol::Query::List {
                    listing: be_block_protocol::Listing::Children(BlockParent::Block(of)), ..
                } if of == folder)
            })
    });
    let settled = || {
        flush_and_send();
        wait_until(
            "the folder is listed, with no listing under way",
            |shared| shared.graph.ready(Query::Children(folder)) && !shared.graph.refreshing(),
        );
    };
    settled();
    let before = *listed.borrow();
    let mut made = Vec::new();
    for _ in 0..3 {
        made.push(inside("Made alone"));
        settled();
    }
    made.extend((0..3).map(|_| inside("Made together")));
    settled();
    wait_until("each block is shown as the server has it", |shared| {
        made.iter().all(|block| {
            shared
                .graph
                .get(*block)
                .is_some_and(|node| node.changed > 0)
        })
    });
    assert_eq!(*listed.borrow(), before, "the folder is not listed again");
    let shown = query(Query::Children(folder));
    assert!(
        made.iter()
            .all(|block| shown.iter().any(|node| node.id == *block)),
        "the folder holds each block made in it: {shown:?}"
    );
}
