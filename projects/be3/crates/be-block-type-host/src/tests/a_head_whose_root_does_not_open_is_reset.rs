use super::*;
use be_block_protocol::Listing;

/// Nothing tells what a head whose root node does not open holds or references, so the blank
/// written over it says what it holds and references itself: the block opens again, and the server
/// lists none of what it referenced before.
#[test]
fn a_head_whose_root_does_not_open_is_reset() {
    with_test_types(|peer, shared, mut replicas| async move {
        let (block, unreadable) =
            opened_on_a_spoiled_head((&peer, &shared), &mut replicas, |store, [root, _]| {
                damage(store, root);
            })
            .await;
        assert_eq!(unreadable, None, "a blank was written over the block");
        let head = peer.remote_head(block).await.expect("the server answers");
        let head = head.expect("the block has a head");
        let blank = peer.load_head(block, head).await.expect("the head loads");
        let content = peer.load_manifest(&blank.manifest).await;
        content.expect("its content opens");
        let listed = peer.list(Listing::References(block)).await;
        assert_eq!(listed.expect("the server lists"), []);
    });
}
