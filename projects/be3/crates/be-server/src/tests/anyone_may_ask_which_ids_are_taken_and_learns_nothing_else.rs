use super::*;

/// An account may know that an id is taken, whoever's block has it, and is told so for each it asks
/// of, up to a cap: a summary answers none for one it may not know of as for one that isn't there.
#[tokio::test]
async fn anyone_may_ask_which_ids_are_taken_and_learns_nothing_else() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    let mut other = harness.member("other@example.com").await;
    owner.personal().await;
    other.personal().await;
    let block = owner.create_block(BlockParent::Root).await;
    let asked = vec![Uuid::new_v4(), block];
    let taken = other
        .call(|peer| peer.read::<Vec<Uuid>>(Query::Taken(asked.clone())))
        .await
        .unwrap();
    assert_eq!(taken, [block]);
    let known = other
        .call(|peer| {
            peer.read::<Vec<Option<BlockSummary>>>(Query::Blocks {
                blocks: asked.clone(),
                contents: false,
                held: Vec::new(),
            })
        })
        .await
        .unwrap();
    assert_eq!(known, [None, None]);
    let past = vec![block; be_block_protocol::MAX_SUMMARIES_ASKED + 1];
    let refused = other
        .call(|peer| peer.read::<Vec<Uuid>>(Query::Taken(past)))
        .await;
    assert!(
        matches!(&refused, Err(error) if error.code == ErrorCode::InvalidRequest),
        "{refused:?}"
    );
    harness.stop().await;
}
