use super::a_graph_change_reaches_only_the_members_who_may_see_it::join;
use super::*;
use be_block_graph::Access;
use be_block_keys::{Below, Entry};

/// Every reader of a log fetches each entry for good, so one may be only so large: here a grant
/// that says it commits to thousands of blocks, which it need not.
#[tokio::test]
async fn an_access_log_entry_is_bounded() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    let organization = owner.organization("bounded").await;
    let block = owner.create_block(BlockParent::Root).await;
    let (_viewer, account) =
        join(&harness, &mut owner, organization, "viewer@example.com", 1).await;
    let signed = owner
        .signed_grant(block, account, Access::View)
        .await
        .unwrap();
    let below = |blocks: usize| {
        let secret = test_secret(owner.id());
        let below = (0..blocks).map(|_| Below {
            block: Uuid::new_v4().into_bytes(),
            head: [0; 32],
        });
        Entry::decode(&signed)
            .unwrap()
            .committing(&secret, below.collect())
            .encode()
    };
    let (large, small) = (below(2_000), below(10));
    assert!(large.len() > crate::limits::MAX_SEALED_BYTES);

    let refused = owner
        .send_grant(block, account, Access::View, Some(large))
        .await;
    assert!(
        matches!(&refused, Err(error) if error.message.starts_with("an access log entry may be at most")),
        "{refused:?}"
    );
    owner
        .send_grant(block, account, Access::View, Some(small))
        .await
        .unwrap();

    harness.stop().await;
}
