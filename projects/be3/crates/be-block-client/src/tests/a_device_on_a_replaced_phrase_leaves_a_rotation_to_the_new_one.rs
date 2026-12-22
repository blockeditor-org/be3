use super::*;

use be_block_graph::Access;
use be_type_text::{TextBlock, TextContent};

/// A device still on a phrase its account replaced is asked to rotate a workspace a guest left.
/// The new epoch would be sealed to the replaced phrase alone, which no other device of the
/// account opens, so the server refuses it and the rotation stays due: a device on the new
/// phrase makes it, and reads what is written under it.
#[tokio::test]
async fn a_device_on_a_replaced_phrase_leaves_a_rotation_to_the_new_one() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let guest = harness.member(&owner, "guest@example.com").await;
    let team = workspace(&owner, "Team").await;
    let note = owner
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let identity = owner.verified_identity(guest.account()).unwrap();
    owner
        .share(team, guest.account(), Access::View, &identity)
        .await
        .unwrap();
    guest.refresh_keys(None).await.unwrap();
    let fresh = new_phrase(
        &owner.connection(),
        owner.account(),
        owner.keys().identity(),
    )
    .await;
    guest.leave(team).await.unwrap();

    let due = |work: be_block_protocol::KeyWork| work.rotations.contains(&team);
    assert!(due(owner.key_work().await.unwrap()));
    let refused = owner.tend().await;
    assert!(
        matches!(refused, Err(ClientError::Refused(..))),
        "{refused:?}"
    );
    assert!(due(owner.key_work().await.unwrap()));

    let moved = harness.on_phrase(&owner, fresh).await;
    moved.tend().await.unwrap();
    assert!(!due(moved.key_work().await.unwrap()));
    moved
        .save(note, &TextBlock::of("after they left"), None)
        .await
        .unwrap();
    assert_eq!(text(&moved, note).await, "after they left");

    harness.stop().await;
}
