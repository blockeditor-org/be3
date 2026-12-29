use be_block_client::KeptEdit;
use be_type_example_counter::CounterContent;

use super::*;

/// Edits kept of a block were set aside as they did not open. Once they do, the person is told that
/// they were not sent, once.
#[test]
fn edits_set_aside_that_read_again_are_told_once() {
    with_test_types(|peer, shared, replicas| async move {
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        let typed = |bytes: &[u8]| KeptEdit::Frame {
            editor: 1,
            bytes: bytes.to_vec(),
        };
        let edits = vec![(1, typed(b"one")), (2, typed(b"two"))];
        peer.keep_open_edits(
            block,
            OpenEdits::default(),
            edits,
            Vec::new(),
            true,
            Vec::new(),
        )
        .await
        .expect("they are kept");
        peer.set_aside_open_edits(block)
            .expect("they are set aside");

        replicas.read_set_aside(&peer, &shared);
        replicas.read_set_aside(&peer, &shared);
        assert_eq!(
            shared.lock().unwrap().reported,
            [
                "2 changes to a block that this device could not read before read now, but were not sent."
            ]
        );
    });
}
