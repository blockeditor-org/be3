use super::a_share_link_grants_view_to_an_account_no_one_granted::personal;
use super::an_owner_only_block_is_read_by_its_author_alone::wrapped_by_keys;
use super::*;

use be_block_graph::{Access, SETTINGS_TYPE};
use be_type_text::TextContent;

/// A note whose settings hold a secret is carried with it, the first time and as it changed since:
/// whoever may edit the note opens its settings, and never the secret.
#[tokio::test]
async fn a_secret_carried_to_a_server_stays_its_owners_alone() {
    let harness = Harness::start().await;
    let alice = personal(&harness, "alice@example.com").await;
    let bob = personal(&harness, "bob@example.com").await;
    let (store, refs) = (MemoryStore::new(), refs::RefsDb::memory());
    let local = local_peer_with(Uuid::now_v7(), Uuid::now_v7(), &refs, &store);
    let note = local
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    saved(&local, note, &["a note"]).await;
    let [settings, secret] = [(); 2].map(|()| Uuid::now_v7());
    let empty = be_block_content::BlockMetadata::default();
    for (block, kind, parent, owner_only) in [
        (settings, SETTINGS_TYPE, note, false),
        (secret, TextContent::CONTENT_TYPE, settings, true),
    ] {
        local
            .create_block(block, kind, BlockParent::Block(parent), &empty, owner_only)
            .await
            .unwrap();
    }
    let first = saved(&local, secret, &["a key"]).await[0];
    let blocks = [
        (note, BlockParent::Root),
        (settings, BlockParent::Block(note)),
        (secret, BlockParent::Block(settings)),
    ];
    let device = harness.device(&alice, &refs, &store).await;
    device.carry(&local, &[], &blocks).await.unwrap();
    device.drain(|_| false).await.unwrap();
    assert!(device.unsent().is_empty());
    assert!(device.summary(secret).await.unwrap().owner_only);
    assert_eq!(text(&harness.second(&alice).await, secret).await, "a key");

    saved_from(&local, secret, Some(first), &["a newer key"]).await;
    device.carry(&local, &[], &blocks).await.unwrap();
    device.drain(|_| false).await.unwrap();
    assert_eq!(
        text(&harness.second(&alice).await, secret).await,
        "a newer key"
    );

    befriend(&alice, &bob).await;
    alice.refresh_keys(None).await.unwrap();
    let identity = alice.verified_identity(bob.account()).unwrap();
    alice
        .share(note, bob.account(), Access::Edit, &identity)
        .await
        .unwrap();
    bob.refresh_keys(None).await.unwrap();
    assert_eq!(text(&bob, note).await, "a note");
    assert!(bob.open::<TextContent>(secret).await.is_err());
    assert_eq!(wrapped_by_keys(&harness, secret), 0);

    harness.stop().await;
}
