use super::*;

use be_block_store::ObjectStore;
use be_type_text::TextContent;

/// A commit the device does not hold ends the walk of its held history there; once it is
/// fetched, the next listing walks on through it, whether the head stayed or moved on meanwhile.
#[tokio::test]
async fn a_held_history_lists_a_commit_fetched_after_a_listing_missed_it() {
    let store = MemoryStore::new();
    let peer = local_peer_on(&store);
    let team = workspace(&peer, "Team").await;
    for moves_on in [false, true] {
        let note = peer
            .create::<TextContent>(BlockParent::Block(team))
            .await
            .unwrap();
        let mut commits = saved(&peer, note, &["one", "two", "three"]).await;
        let gap = commits[1];
        let bytes = store.get(gap.hash()).unwrap().unwrap();
        store.remove(gap.hash()).unwrap();
        assert_eq!(
            listed(&peer, note).await,
            marked(&commits[2..], commits[2]),
            "the walk ends at the commit not held"
        );
        if moves_on {
            commits.extend(saved_from(&peer, note, Some(commits[2]), &["four"]).await);
            assert_eq!(
                listed(&peer, note).await,
                marked(&commits[2..], commits[3])
            );
        }
        let head = *commits.last().unwrap();
        store.put(&bytes).unwrap();
        assert_eq!(
            listed(&peer, note).await,
            marked(&commits, head),
            "fetched (the head moved on: {moves_on}), the commit and what is behind it are listed"
        );
    }
}
