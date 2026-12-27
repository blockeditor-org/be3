use super::*;

/// Only a reset goes over what does not open: any other write of the block fails, and what the
/// server has stays, which another device may still read.
#[test]
fn a_write_on_a_head_whose_root_does_not_open_fails() {
    with_test_types(|peer, _, _| async move {
        let changed = Sections::of(&["changed"; 10]);
        let content = be_block_client::NewContent::of(&changed, peer.organization());
        for forced in [false, true] {
            let (block, head) = spoiled_head(&peer, |store, [root, _]| damage(store, root)).await;
            let saved = match forced {
                false => peer.save(block, &changed, Some(head)).await,
                true => {
                    peer.force_update(block, Sections::CONTENT_TYPE, &content)
                        .await
                }
            };
            assert!(saved.is_err(), "{saved:?}");
            let now = peer.remote_head(block).await.expect("the server answers");
            assert_eq!(now, Some(head));
        }
    });
}
