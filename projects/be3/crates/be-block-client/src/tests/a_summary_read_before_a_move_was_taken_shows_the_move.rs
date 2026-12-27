use be_type_text::TextContent;

use super::*;

/// An answer may be from before a move that the server has taken by the time it is read, with
/// nothing left in the outbox to lay over it.
#[tokio::test]
async fn a_summary_read_before_a_move_was_taken_shows_the_move() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let team = workspace(&owner, "Team").await;
    let from = BlockParent::Block(team);
    let note = owner.create::<TextContent>(from).await.unwrap();

    let since = owner.sent_since();
    let answered = owner.summary(note).await.unwrap();
    owner.keep_move(note, BlockParent::Root).unwrap();
    owner.drain(|_| false).await.unwrap();

    assert_eq!(
        owner.summary_with_outbox(answered.clone()).parent,
        Some(from)
    );
    let shown = owner.summary_since(answered.clone(), since);
    assert_eq!(shown.parent, Some(BlockParent::Root));
    // Another device moved it back since, as a read asked for after the move says.
    let shown = owner.summary_since(answered, owner.sent_since());
    assert_eq!(shown.parent, Some(from));
    harness.stop().await;
}
