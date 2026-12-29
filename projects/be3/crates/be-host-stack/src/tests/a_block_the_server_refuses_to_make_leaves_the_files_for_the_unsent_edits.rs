use super::*;

/// A block the server will not make (its name is too large for it) leaves the files for the
/// unsent edits, where it can be restored or discarded; its open replica does not try to join
/// a session the server cannot have. Discarded, nothing is kept of what is typed in it after.
#[test]
fn a_block_the_server_refuses_to_make_leaves_the_files_for_the_unsent_edits() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    create(
        block,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("n".repeat(70 * 1024)),
        None,
        false,
    );
    ask_for(vec![Query::Block(block)]);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 2);
    wait_for_count(block, 2);

    wait_until("set the refused block aside", |shared| {
        shared
            .unsent
            .iter()
            .any(|unsent| unsent.block == block && unsent.refused.is_some())
            && shared.graph.get(block).is_none()
    });
    flush_and_send();
    assert!(
        crate::wait_until("read the error", |shared| Some(shared.error.clone())).is_none(),
        "the refused block's replica tried to join a session the server does not have"
    );
    assert_eq!(
        count_of(block),
        Some(2),
        "what was made of it is still shown"
    );
    let said = crate::wait_until("read the sync error", |shared| {
        Some(shared.sync_error.clone())
    })
    .unwrap_or_default();
    assert!(
        said.contains(crate::refusal(be_block_protocol::ErrorCode::InvalidRequest))
            && !said.contains("InvalidRequest"),
        "the refusal is said in words, its code kept out: {said}"
    );

    // Asked for by itself it is said to be refused, by a listing asked later too: an empty answer
    // would say that it is nowhere, and what names it would have another made in its place.
    for _ in 0..2 {
        wait_until("said that it was refused", |shared| {
            let why = shared.graph.failure(Query::Block(block));
            why.is_some_and(|why| why.contains("refused"))
        });
        assert!(!crate::ready(Query::Block(block)));
        want(Owner::Editor(u64::MAX), Vec::new());
        flush();
        ask_for(vec![Query::Block(block)]);
    }
    discard_listed(block);
    wait_until("heard that it is nowhere", |shared| {
        shared.graph.ready(Query::Block(block))
    });

    // An editor still open on it has nowhere to type to.
    add(block, 1);
    flush();
    crate::wait_until("read what is left of it", |shared| {
        let peer = shared.peer.as_ref()?;
        assert!(shared.unsent.is_empty() && peer.unsent().is_empty());
        assert!(peer.open_edits(block).is_none(), "its edits are kept");
        assert_eq!(peer.pending().operations, 0);
        Some(())
    });
}
