use super::*;

/// A rename of a block with content waits for the server as a commit: until that is taken, the
/// name the server still gives the block, in answer to the rename or to a listing, does not
/// come back.
#[test]
fn a_new_name_stays_shown_until_the_server_answers() {
    let harness = Harness::relayed();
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

    harness.relay().hold_requests(true);
    set_name(block, Some("Trip".to_owned()));
    assert!(crate::finish_commands(std::time::Duration::from_secs(10)));
    let name = || {
        crate::wait_until("read the name", |shared| {
            Some(
                shared
                    .graph
                    .get(block)
                    .and_then(|node| node.metadata.name()),
            )
        })
    };
    assert_eq!(name().as_deref(), Some("Trip"));

    harness.relay().hold_requests(false);
    flush_and_send();
    assert_eq!(name().as_deref(), Some("Trip"));
}
