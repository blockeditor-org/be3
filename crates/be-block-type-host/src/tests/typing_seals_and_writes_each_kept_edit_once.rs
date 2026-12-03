use be_block_content::BlockContent;
use be_type_text::{TextBlock, TextContent};

use super::*;

/// Typing n keys keeps each edit on the device once, sealed and written as it comes, not the
/// whole of what waits again after each: n edits in all, though many wait at once. What the
/// device keeps is the replica's local edits, in order.
#[test]
fn typing_seals_and_writes_each_kept_edit_once() {
    let clock = be_block_client::Clock::manual();
    with_test_types_on(clock, |peer, shared, mut replicas| async move {
        let block = peer
            .create::<TextContent>(BlockParent::Root)
            .await
            .expect("the text is made");
        peer.save(block, &TextBlock::of(""), None)
            .await
            .expect("the empty text is published");
        // Offline, nothing takes the edits from what is kept: they pile up.
        peer.detach();
        replicas
            .open((&peer, &shared), block, TextContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        replicas.pump((&peer, &shared)).await;
        let editor = 7;
        let mut mirror =
            attach_mirror::<TextContent>(&peer, &shared, &mut replicas, block, editor).await;
        let keys = 12;
        let kept_before = replicas.edits_kept;
        let mut most_waiting = 0;
        for key in 0..keys {
            type_at_start(&mut replicas, block, editor, &mut mirror, &key.to_string());
            replicas.pump((&peer, &shared)).await;
            receive_frames(&shared, &mut replicas, block, editor, &mut mirror);
            let waiting = peer
                .open_edits(block)
                .map_or(0, |(kept, _)| kept.edits.len());
            most_waiting = most_waiting.max(waiting);
        }
        let written = replicas.edits_kept - kept_before;
        assert!(
            most_waiting > 1,
            "the edits did not pile up: {most_waiting}"
        );
        assert!(
            written <= keys,
            "{written} edits sealed and written for {keys} keys"
        );
        let (kept, opened) = peer.open_edits(block).expect("kept");
        let (edits, _) = opened.expect("they open");
        assert_eq!(edits.len(), kept.edits.len());
        assert!(
            edits
                .iter()
                .all(|edit| matches!(edit, be_block_client::KeptEdit::Frame { editor: 7, .. })),
            "{edits:?}"
        );
    });
}
