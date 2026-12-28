use super::a_block_followed_as_known_is_told_of_its_own_changes_alone::describe;
use super::a_read_that_does_not_follow_known_blocks_leaves_what_their_follower_is_told_as_it_was::read;
use super::*;

/// Refused, a large index of blocks the reader may only know exist would be asked for again
/// without end.
#[tokio::test]
async fn a_read_answers_every_known_block_and_follows_as_many_as_a_connection_may() {
    let harness = Harness::start().await;
    let mut writer = harness.member("author@example.com").await;
    let organization = writer.organization("notes").await;
    let mut blocks = Vec::new();
    for _ in 0..3 {
        blocks.push(writer.create_block(BlockParent::Root).await);
    }
    let [first, within, past] = blocks[..] else {
        unreachable!();
    };
    let mut follower = harness
        .second_connection(&writer.token.clone(), organization)
        .await;
    read(&mut follower, &[first], true).await;
    let room = crate::limits::MAX_FOLLOWS_PER_CONNECTION - 1;
    let mut asked = vec![within];
    asked.resize_with(room, Uuid::new_v4);
    asked.push(past);
    let answered = read(&mut follower, &asked, true).await;
    assert_eq!(answered.len(), asked.len());
    assert!(answered[0].is_some() && answered[room].is_some());

    for (block, told) in [(first, true), (within, true), (past, false)] {
        describe(&mut writer, block, &[], b"renamed").await;
        assert_eq!(follower.told(Topic::Known(block)).await, told);
    }
    read(&mut follower, &[past], true).await;
    describe(&mut writer, past, &[], b"renamed again").await;
    assert!(
        follower.told(Topic::Known(past)).await,
        "those that are not there took no room for good"
    );

    harness.stop().await;
}
