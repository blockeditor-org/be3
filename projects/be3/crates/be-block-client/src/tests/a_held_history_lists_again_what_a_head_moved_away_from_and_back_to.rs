use super::*;

use be_type_text::TextContent;

/// A held history listed while the head moves back to an older commit (another device's
/// history taking over) and then on to the newer one again lists the whole history each time:
/// what one listing left out is walked again by the next.
#[tokio::test]
async fn a_held_history_lists_again_what_a_head_moved_away_from_and_back_to() {
    let peer = local_peer();
    let team = workspace(&peer, "Team").await;
    let note = peer
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let commits = saved(&peer, note, &["one", "two", "three"]).await;
    let (first, last) = (commits[0], commits[2]);
    assert_eq!(listed(&peer, note).await, marked(&commits, last));

    let behind = |_, _| false;
    peer.kept_refs().set_remote(note, first, behind).unwrap();
    assert_eq!(listed(&peer, note).await, marked(&commits[..1], first));
    peer.kept_refs().set_remote(note, last, behind).unwrap();
    assert_eq!(
        listed(&peer, note).await,
        marked(&commits, last),
        "the head moved back to the last commit lists the whole history again"
    );
}
