use super::a_block_followed_as_known_is_told_of_its_own_changes_alone::describe;
use super::*;

/// Reads the summaries of `blocks`, following them as blocks known of (`Topic::Known`) or not.
pub(super) async fn read(
    client: &mut TestClient,
    blocks: &[Uuid],
    follow: bool,
) -> Vec<Option<BlockSummary>> {
    client
        .call(|peer| {
            peer.ask::<Vec<Option<BlockSummary>>>(
                Query::Blocks {
                    blocks: blocks.to_vec(),
                    contents: false,
                    held: Vec::new(),
                },
                follow,
            )
        })
        .await
        .expect("the read is answered")
}

/// A device reads the summary of a block it follows for more than what it shows (where a block
/// that left a tree went). Such a read that takes a change first must not stand for the
/// follower's own, which would then never hear of it. One read follows several blocks.
#[tokio::test]
async fn a_read_that_does_not_follow_known_blocks_leaves_what_their_follower_is_told_as_it_was() {
    let harness = Harness::start().await;
    let mut writer = harness.member("author@example.com").await;
    let organization = writer.organization("notes").await;
    let blocks = [
        writer.create_block(BlockParent::Root).await,
        writer.create_block(BlockParent::Root).await,
    ];
    let mut follower = harness
        .second_connection(&writer.token.clone(), organization)
        .await;
    let summaries = read(&mut follower, &blocks, true).await;
    assert!(summaries.iter().all(Option::is_some) && summaries.len() == 2);

    for block in blocks {
        describe(&mut writer, block, &[], b"renamed").await;
        assert!(
            follower.told(Topic::Known(block)).await,
            "one read followed both"
        );
    }
    read(&mut follower, &blocks, false).await;
    for block in blocks {
        describe(&mut writer, block, &[], b"renamed again").await;
        assert!(
            !follower.told(Topic::Known(block)).await,
            "the other read stands for none of the follower's"
        );
    }
    read(&mut follower, &blocks, true).await;
    for block in blocks {
        describe(&mut writer, block, &[], b"and again").await;
        assert!(
            follower.told(Topic::Known(block)).await,
            "told again once the follower read them"
        );
    }

    harness.stop().await;
}
