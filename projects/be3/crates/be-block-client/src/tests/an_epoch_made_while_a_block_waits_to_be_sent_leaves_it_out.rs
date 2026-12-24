use super::*;

use be_block_graph::Access;
use be_type_text::{TextBlock, TextContent};

/// A note made offline waits in the outbox when its workspace needs a new epoch, a viewer having
/// been one of those who held the last: the epoch gives the note no keys, which the server would
/// refuse for a block it does not have, and the whole epoch with them. What is made next in the
/// workspace is made, and the note is sent and read.
#[tokio::test]
async fn an_epoch_made_while_a_block_waits_to_be_sent_leaves_it_out() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let member = harness.member(&owner, "member@example.com").await;
    let team = workspace(&owner, "Team").await;
    let public = owner.verified_identity(member.account()).unwrap();
    owner
        .share(team, member.account(), Access::Edit, &public)
        .await
        .unwrap();

    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let laptop = harness.device(&member, &refs, &store).await;
    laptop.summary(team).await.unwrap();
    laptop.refresh_keys(None).await.unwrap();
    drop(laptop);

    let offline = harness.offline(&member, &refs, &store);
    let note = offline
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let kept = offline
        .save(note, &TextBlock::of("written while away"), None)
        .await;
    assert!(matches!(kept, Ok(Saved::Kept(_))), "{kept:?}");
    for access in [Access::View, Access::Edit] {
        owner.grant(team, member.account(), access).await.unwrap();
    }
    let epochs = |peer: &Peer<MemoryStore>| peer.keys().keys_of(team, KeyKind::Scope).len();
    let before = epochs(&offline);

    harness.reconnect(&offline, member.token()).await;
    offline.summary(team).await.unwrap();
    assert!(offline.creating(note));
    offline
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .expect("a block is made beside the one that waits");
    assert!(epochs(&offline) > before, "no epoch was made");

    let drained = offline.drain(|_| false).await.unwrap();
    assert!(
        drained.contains(&Drained::Created { block: note }),
        "{drained:?}"
    );
    assert_eq!(text(&owner, note).await, "written while away");

    harness.stop().await;
}
