use super::*;

/// A rename the server refuses is an edit it refused, not the block: that stays in the files,
/// under the name the server has.
#[test]
fn a_name_the_server_refuses_is_taken_back_in_the_files() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    create(
        block,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Plan"),
        None,
        false,
    );
    flush_and_send();

    set_name(block, Some("n".repeat(70 * 1024)));
    wait_until("set the refused name aside", |shared| {
        shared
            .unsent
            .iter()
            .any(|unsent| unsent.block == block && unsent.refused.is_some())
    });
    flush_and_send();
    assert_eq!(
        crate::wait_until("read the name", |shared| Some(
            shared.graph.get(block).map(|node| node.metadata.name())
        )),
        Some(Some("Plan".to_owned())),
        "the block stays in the files, under the name the server has"
    );
    let said = crate::wait_until("read the sync error", |shared| {
        Some(shared.sync_error.clone())
    })
    .unwrap_or_default();
    assert!(
        said.starts_with("The server refused an edit to “Plan”"),
        "the block was made: only an edit to it was refused: {said}"
    );

    refetch(Query::Roots);
    wait_until("listed the files again", |shared| {
        shared.graph.ready(Query::Roots)
    });
    assert!(
        crate::wait_until("read whether the block is listed", |shared| Some(
            shared.graph.get(block).is_some()
        )),
        "the block stays in the files when they are listed again"
    );
}
