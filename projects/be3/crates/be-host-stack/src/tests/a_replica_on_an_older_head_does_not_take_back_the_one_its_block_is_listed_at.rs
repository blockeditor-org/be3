use be_block_type_host::Host as _;

use super::*;

/// As one opens again on the head its session's journal starts from: what version control reads
/// meanwhile is the block's newest, not what it held before.
#[test]
fn a_replica_on_an_older_head_does_not_take_back_the_one_its_block_is_listed_at() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 5);
    wait_for_count(block, 5);
    flush_and_send();
    let listed = || with_shared(|held| held.graph.get(block).and_then(|node| node.head)).flatten();
    let newest = listed();
    assert!(newest.is_some());

    let held = stack().lock().unwrap();
    let shared = std::sync::Arc::clone(&held.as_ref().expect("the stack runs").shared);
    drop(held);
    let older = be_block_commit::CommitId::from_hash(be_lib_parts::Hash::of(b"older"));
    let status = be_sdk_type_api::Status {
        head: Some(older),
        ..Default::default()
    };
    crate::worker::Shared::status(&shared, block, &status, true);
    assert_eq!(listed(), newest);
}
