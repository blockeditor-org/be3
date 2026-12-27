use be_sdk_type_api::Change;
use be_type_text::TextContent;

use super::*;

/// A note just made is typed in, in a session this device made up until the server has the
/// block. Its replica is then opened again in the server's session: undo and redo go on with
/// what was typed before.
#[test]
fn a_new_text_typed_in_before_its_session_joins_is_undone_after() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = Uuid::new_v4();
        peer.keep_creation(
            block,
            TextContent::CONTENT_TYPE,
            BlockParent::Root,
            &be_block_content::BlockMetadata::default(),
            false,
        )
        .await
        .expect("the block is kept here");
        replicas
            .open((&peer, &shared), block, TextContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        let mut mirror =
            attach_mirror::<TextContent>(&peer, &shared, &mut replicas, block, 7).await;
        for word in ["three", "two ", "one "] {
            type_at_start(&mut replicas, block, 7, &mut mirror, word);
            // A step of its own, however soon it comes.
            let split = be_sdk_type_guest::editor::FromEditor::Break.encode();
            replicas.relay_from_editor(block, 7, split, std::time::Instant::now());
            replicas.pump((&peer, &shared)).await;
            receive_frames(&shared, &mut replicas, block, 7, &mut mirror);
        }
        peer.drain(|_| false).await.expect("the creation is sent");
        // Typed while the join is out, which holds none of it.
        replicas.hold_rejoins(true);
        while !replicas.joining() {
            replicas.created((&peer, &shared));
            step(&peer, &shared, &mut replicas).await;
            drain_all(&peer, &shared, &mut replicas, block).await;
        }
        receive_frames(&shared, &mut replicas, block, 7, &mut mirror);
        type_at_start(&mut replicas, block, 7, &mut mirror, "zero ");
        assert_eq!(
            text_of(&peer, &shared, &mut replicas, block).await,
            "zero one two three"
        );
        replicas.hold_rejoins(false);
        joined_after_a_drain(&peer, &shared, &mut replicas, block).await;
        for (change, shows) in [
            (Change::Undo, "one two three"),
            (Change::Undo, "two three"),
            (Change::Undo, "three"),
            (Change::Redo, "two three"),
        ] {
            let changed = replicas.change((&peer, &shared), block, change).await;
            assert!(changed, "a step is there");
            assert_eq!(text_of(&peer, &shared, &mut replicas, block).await, shows);
        }
        assert_nothing_lost(&shared, &replicas, block);
    });
}
