use super::*;

use be_type_text::TextContent;

/// A head moved to a merge lists the side it brought in beside the one listed before.
#[tokio::test]
async fn a_held_history_lists_both_sides_of_a_merge() {
    let peer = local_peer();
    let team = workspace(&peer, "Team").await;
    let note = peer
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let mut commits = saved(&peer, note, &["one", "two"]).await;
    let (first, ours) = (commits[0], commits[1]);
    assert_eq!(listed(&peer, note).await, marked(&commits, ours));

    let key = peer.sealing_key(note).await.unwrap();
    let base = peer.commits().get(ours).unwrap();
    let theirs = peer
        .commits()
        .put(
            key,
            &be_block_commit::Commit::new(base.manifest.clone(), peer.account(), base.time + 1)
                .with_parent(Some(first)),
        )
        .unwrap();
    let merge = peer
        .commits()
        .put(
            key,
            &be_block_commit::Commit::new(base.manifest, peer.account(), base.time + 2)
                .with_parents(vec![ours, theirs]),
        )
        .unwrap();
    commits.extend([theirs, merge]);
    peer.kept_refs()
        .set_remote(note, merge, |_, _| false)
        .unwrap();
    assert_eq!(listed(&peer, note).await, marked(&commits, merge));
}
