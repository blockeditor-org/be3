use super::*;

use be_block_graph::Access;
use be_block_protocol::Unsealed;
use be_type_text::{TextBlock, TextContent};

/// Ann shares a workspace with her contact Ben, who reads none of it yet, and takes a new phrase
/// whose key change never reaches him. Once Ben accepts a new link of hers, what she sealed from
/// the old key opens for none of his devices, so key work lists the key and she seals it again.
#[tokio::test]
async fn a_key_a_contact_sealed_before_its_chain_broke_is_sealed_again_after_a_new_link() {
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
    let scope = ann.keys().scope_key(team).unwrap();
    let due = Unsealed {
        key: scope,
        account: ben.account(),
    };

    let fresh = new_phrase(&ann.connection(), ann.account(), ann.keys().identity()).await;
    let moved = harness.on_phrase(&ann, fresh).await;
    moved.refresh_keys(None).await.unwrap();
    assert!(
        !moved.key_work().await.unwrap().unsealed.contains(&due),
        "listed while Ben may still follow the change and open it"
    );
    let gone = harness
        .database()
        .execute(
            "DELETE FROM mailbox WHERE account_id = ?1 AND kind = 'key-change'",
            [ben.account().to_string()],
        )
        .unwrap();
    assert_eq!(gone, 1);

    befriend(&moved, &ben).await;
    moved.tend().await.unwrap();
    assert!(!moved.key_work().await.unwrap().unsealed.contains(&due));
    assert_eq!(text(&ben, note).await, "for the team");

    harness.stop().await;
}
