use super::*;

/// The server cannot read its store as the blocks at the root and one block are asked for: neither
/// is taken for nothing being there, which would have the account's settings made anew.
#[test]
fn a_listing_the_servers_store_fails_is_a_failure_and_no_empty_answer() {
    let harness = Harness::relayed();
    harness.connect();
    wait_until("connected", |shared| shared.connected && !shared.arriving);
    harness.server.fail_reads(Some(std::sync::Arc::new(|query| {
        use be_block_protocol::Query::{Blocks, List};
        matches!(
            query,
            List { .. }
                | Blocks {
                    contents: false,
                    ..
                }
        )
    })));
    let queries = [Query::Roots, Query::Block(Uuid::new_v4())];
    ask_for(queries.to_vec());
    // Listed as it connected.
    refetch(Query::Roots);
    wait_until("both failed", |shared| {
        (queries.iter()).all(|query| shared.graph.failure(*query).is_some())
    });
    assert!(!queries.iter().any(|query| ready(*query)));
    assert!(status().connected);

    harness.server.fail_reads(None);
    queries.into_iter().for_each(refetch);
    wait_until("both are answered", |shared| {
        queries.iter().all(|query| shared.graph.ready(*query))
    });
}
