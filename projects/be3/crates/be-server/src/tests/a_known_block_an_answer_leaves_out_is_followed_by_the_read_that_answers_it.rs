use super::a_block_followed_as_known_is_told_of_its_own_changes_alone::describe;
use super::a_read_that_does_not_follow_known_blocks_leaves_what_their_follower_is_told_as_it_was::read;
use super::*;

/// The reader asks again for those left out. Were they followed before, one it gives up on would
/// hold its room for as long as the connection lasts.
#[tokio::test]
async fn a_known_block_an_answer_leaves_out_is_followed_by_the_read_that_answers_it() {
    let harness = Harness::start().await;
    let mut writer = harness.member("author@example.com").await;
    let organization = writer.organization("notes").await;
    let metadata = |byte| vec![byte; crate::limits::MAX_METADATA_BYTES];
    let mut blocks = Vec::new();
    for _ in 0..crate::SUMMARY_BYTES / crate::limits::MAX_METADATA_BYTES + 2 {
        let block = writer.create_block(BlockParent::Root).await;
        describe(&mut writer, block, &[], &metadata(1)).await;
        blocks.push(block);
    }
    let mut follower = harness
        .second_connection(&writer.token.clone(), organization)
        .await;
    let answered = read(&mut follower, &blocks, true).await.len();
    assert!((1..blocks.len()).contains(&answered), "{answered}");
    let (last, left_out) = (blocks[answered - 1], blocks[answered]);
    for (block, told) in [(last, true), (left_out, false)] {
        describe(&mut writer, block, &[], &metadata(2)).await;
        assert_eq!(follower.told(Topic::Known(block)).await, told);
    }
    read(&mut follower, &blocks[answered..], true).await;
    describe(&mut writer, left_out, &[], &metadata(3)).await;
    assert!(follower.told(Topic::Known(left_out)).await);

    harness.stop().await;
}
