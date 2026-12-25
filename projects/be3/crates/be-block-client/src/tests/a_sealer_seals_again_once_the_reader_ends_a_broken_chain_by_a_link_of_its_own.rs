use super::*;

use be_block_graph::Access;
use be_type_text::{TextBlock, TextContent};

use crate::Event;

/// Ann shares a workspace with Ben, then takes two new phrases, and the first change never reaches
/// him: the second waits in his mailbox, which he can not follow. Once Ann accepts a link of his,
/// his device deletes that change last, and that alone tells hers of the key work it leaves.
#[tokio::test]
async fn a_sealer_seals_again_once_the_reader_ends_a_broken_chain_by_a_link_of_its_own() {
    let harness = Harness::start().await;
    let ann = harness.owner("ann@example.com").await;
    let ben = harness.member(&ann, "ben@example.com").await;
    let team = workspace(&ann, "Team").await;
    let note = ann
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    ann.save(note, &TextBlock::of("for the team"), None)
        .await
        .unwrap();
    let identity = ann.verified_identity(ben.account()).unwrap();
    ann.share(team, ben.account(), Access::View, &identity)
        .await
        .unwrap();

    let first = new_phrase(&ann.connection(), ann.account(), ann.keys().identity()).await;
    let gone = harness
        .database()
        .execute(
            "DELETE FROM mailbox WHERE account_id = ?1 AND kind = 'key-change'",
            [ben.account().to_string()],
        )
        .unwrap();
    assert_eq!(gone, 1);
    let second = new_phrase(&ann.connection(), ann.account(), &first).await;
    let moved = harness.on_phrase(&ann, second).await;
    moved.refresh_keys(None).await.unwrap();

    let mut events = moved.connection().subscribe();
    befriend(&ben, &moved).await;
    // As the host's worker does: key work is tended when the server tells of it.
    loop {
        if let Event::KeyWorkChanged = events.recv().await.unwrap() {
            moved.tend().await.unwrap();
            if ben.refresh_keys(None).await.is_ok() && ben.keys().scope_key(team).is_some() {
                break;
            }
        }
    }
    assert_eq!(text(&ben, note).await, "for the team");

    harness.stop().await;
}
