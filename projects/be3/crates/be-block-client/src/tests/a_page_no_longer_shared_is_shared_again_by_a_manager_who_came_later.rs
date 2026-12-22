use super::*;

use be_block_graph::Access;
use be_type_text::{TextBlock, TextContent};

/// A page shared with a guest and then no longer has the scope key it had, wrapped under its
/// workspace's key of the time. Whoever is given the workspace after that key was rotated never
/// gets it, nor needs it: the page is in the workspace's scope again, so they share it with a key
/// of its own.
#[tokio::test]
async fn a_page_no_longer_shared_is_shared_again_by_a_manager_who_came_later() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let guest = harness.member(&owner, "guest@example.com").await;
    let leaver = harness.member(&owner, "leaver@example.com").await;
    let later = harness.member(&owner, "later@example.com").await;
    let team = workspace(&owner, "Team").await;
    let page = owner
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    owner
        .save(page, &TextBlock::of("the page"), None)
        .await
        .unwrap();
    let share = async |block: Uuid, with: &Peer<MemoryStore>, access: Access| {
        let identity = owner.verified_identity(with.account()).unwrap();
        owner
            .share(block, with.account(), access, &identity)
            .await
            .unwrap();
    };
    let unshare = async |block: Uuid, with: &Peer<MemoryStore>| {
        owner
            .grant(block, with.account(), Access::None)
            .await
            .unwrap();
        owner.tend().await.unwrap();
    };
    share(team, &leaver, Access::View).await;
    share(page, &guest, Access::View).await;
    unshare(page, &guest).await;
    unshare(team, &leaver).await;
    share(team, &later, Access::Manage).await;
    assert_eq!(text(&later, page).await, "the page");

    let offer = later.offer_scope(page, Access::View).await.unwrap();
    owner.refresh_keys(Some(vec![page])).await.unwrap();
    assert!(owner.keys().has(offer.key));
    assert_eq!(text(&harness.second(&owner).await, page).await, "the page");

    harness.stop().await;
}
