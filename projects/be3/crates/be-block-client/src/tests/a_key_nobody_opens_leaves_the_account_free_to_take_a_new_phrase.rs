use super::*;

use be_block_protocol::{KeySet, Op, PutKeys, WrappedBy, WrappedKey};
use be_type_text::{TextBlock, TextContent};

/// Whoever took an account's sign-in puts a made-up seal of a key in its name, saying its phrase
/// made it. The phrase does not open that, which must not hold the account to a phrase that may
/// have leaked too: its move leaves the seal as it is, and seals again everything it opens.
#[tokio::test]
async fn a_key_nobody_opens_leaves_the_account_free_to_take_a_new_phrase() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let member = harness.member(&owner, "member@example.com").await;
    let team = workspace(&owner, "Team").await;
    let note = owner
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    owner
        .save(note, &TextBlock::of("for the team"), None)
        .await
        .unwrap();
    let identity = owner.verified_identity(member.account()).unwrap();
    owner
        .share(
            team,
            member.account(),
            be_block_graph::Access::Edit,
            &identity,
        )
        .await
        .unwrap();
    // A page of the member's with keys of its own, which the owner reads through the workspace.
    let page = member
        .create_block(
            Uuid::now_v7(),
            be_type_workspace::WorkspaceContent::CONTENT_TYPE,
            BlockParent::Block(team),
            &be_block_content::BlockMetadata::named("Page"),
            false,
        )
        .await
        .unwrap()
        .id;
    let key = member.summary(page).await.unwrap().key.unwrap();
    let old = owner.keys().identity().clone();
    let made_up = WrappedKey {
        key,
        wrapped_by: WrappedBy::Account(owner.account()),
        sealed_by: Some(old.public().0),
        sealed_to: Some(old.public().0),
        sender: owner.account(),
        sealed: b"made up".to_vec(),
    };
    crate::ask(be_block_protocol::write::<(), _>(
        &owner.connection(),
        Some(owner.organization()),
        Op::PutKeys(PutKeys::Rows(KeySet {
            keys: Vec::new(),
            wrapped: vec![made_up],
        })),
    ))
    .await
    .unwrap();

    let fresh = new_phrase(&owner.connection(), owner.account(), &old).await;
    assert_eq!(
        wrap_to(&harness, key, owner.account()),
        (owner.account(), b"made up".to_vec())
    );
    let moved = harness.on_phrase(&owner, fresh).await;
    assert_eq!(text(&moved, note).await, "for the team");

    harness.stop().await;
}
