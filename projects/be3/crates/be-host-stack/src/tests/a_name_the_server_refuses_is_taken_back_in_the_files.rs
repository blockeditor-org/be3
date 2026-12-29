use super::*;

/// A rename the server refuses is an edit it refused, not the block: that stays in the files,
/// under the name the server has.
#[test]
fn a_name_the_server_refuses_is_taken_back_in_the_files() {
    let harness = Harness::start();
    harness.connect();
    let [block, other] = ["Plan", "Other"].map(|name| {
        let block = Uuid::new_v4();
        create(
            block,
            CounterContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Root,
            be_block_content::BlockMetadata::named(name),
            None,
            false,
        );
        block
    });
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
    assert_eq!(
        noticed("“Plan”"),
        "The server refused an edit to “Plan”: the server does not take it as it is. It waits among the unsent edits.",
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

    // The menu counts what waits there: the next is no notice of its own.
    be_host_base::notices::clear();
    set_name(other, Some("n".repeat(70 * 1024)));
    wait_until("set the other's name aside too", |shared| {
        shared.unsent.len() == 2 && !shared.draining
    });
    assert_eq!(notices_about("among the unsent edits"), [""; 0]);
}
