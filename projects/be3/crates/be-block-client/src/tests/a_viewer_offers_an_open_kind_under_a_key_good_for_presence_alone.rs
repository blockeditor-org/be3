use be_block_graph::PREFIXES_TYPE;

use super::*;

/// The log of a workspace hides from a viewer whom it lowered, so they hold its key, and that of a
/// kind in it opened to whoever views a block inside, for presence alone. They still offer the kind's to their contact inside, though
/// never to another device of their own account, which would trust it.
#[tokio::test]
async fn a_viewer_offers_an_open_kind_under_a_key_good_for_presence_alone() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let maker = harness.member(&owner, "maker@example.com").await;
    let viewer = harness.member(&owner, "viewer@example.com").await;
    let gone = harness.member(&owner, "gone@example.com").await;
    let contact = harness.member(&owner, "contact@example.com").await;
    for peer in [&viewer, &gone, &contact] {
        befriend(&maker, peer).await;
    }
    befriend(&viewer, &contact).await;
    let team = workspace(&maker, "Team").await;
    let metadata = be_block_content::BlockMetadata::named("Prefixes");
    let (id, parent) = (Uuid::now_v7(), BlockParent::Block(team));
    let kind = maker.create_block(id, PREFIXES_TYPE, parent, &metadata, false);
    let kind = kind.await.unwrap().id;
    for peer in [&viewer, &gone] {
        let identity = maker.verified_identity(peer.account()).unwrap();
        let shared = maker.share(team, peer.account(), Access::View, &identity);
        shared.await.unwrap();
    }
    maker.open_inside(kind, Access::View).await.unwrap();
    maker.tend().await.unwrap();
    let both = || Some(vec![team, kind]);
    viewer.refresh_keys(both()).await.unwrap();
    for block in [team, kind] {
        viewer.checked_access(block).await.unwrap();
    }
    let removed = maker.grant(team, gone.account(), Access::None).await;
    removed.unwrap();
    maker.tend().await.unwrap();

    viewer.refresh_keys(both()).await.unwrap();
    let key = viewer.keys().scope_key(kind).expect("it holds the key");
    assert_eq!(maker.keys().scope_key(kind), Some(key));
    assert!(viewer.keys().relays(key), "for presence alone");
    let note = maker.create::<TextContent>(BlockParent::Block(team)).await;
    let note = note.unwrap();
    let identity = maker.verified_identity(contact.account()).unwrap();
    let shared = maker.share(note, contact.account(), Access::View, &identity);
    shared.await.unwrap();
    assert_eq!(sealed_to(&harness, key, contact.account()), 0);
    assert_eq!(maker.keys().scope_key(kind), Some(key));
    viewer.tend().await.unwrap();
    assert_eq!(sealed_to(&harness, key, contact.account()), 1);
    let own = viewer.keys().identity().public();
    let offered = viewer.keys().offer_to(key, viewer.account(), &own);
    assert!(offered.is_err(), "not to its own account");

    harness.stop().await;
}
