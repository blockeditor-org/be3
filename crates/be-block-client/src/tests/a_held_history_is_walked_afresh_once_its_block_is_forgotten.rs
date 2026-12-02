use super::*;

use be_type_text::TextContent;

/// A block forgotten on this device (`forget_cached`) lets go of the history walked of it:
/// listed again, it is what a peer that never walked it lists.
#[tokio::test]
async fn a_held_history_is_walked_afresh_once_its_block_is_forgotten() {
    let (account, organization) = (Uuid::now_v7(), Uuid::now_v7());
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let peer = local_peer_with(account, organization, &refs, &store);
    let team = workspace(&peer, "Team").await;
    let note = peer
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let commits = saved(&peer, note, &["one", "two"]).await;
    assert_eq!(listed(&peer, note).await, marked(&commits, commits[1]));

    peer.forget_cached(note).unwrap();
    let after = listed(&peer, note).await;
    drop(peer);
    let fresh = local_peer_with(account, organization, &refs, &store);
    assert_eq!(after, listed(&fresh, note).await);
}
