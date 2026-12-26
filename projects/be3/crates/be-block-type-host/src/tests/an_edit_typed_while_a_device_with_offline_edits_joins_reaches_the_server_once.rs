use be_type_text::TextBlock;

use super::*;

/// As `edits_typed_offline_beside_a_commit_kept_here_reach_the_server_with_it`, with a fourth
/// edit typed while the device joins: the seal the join waits for holds it with the three, so
/// it reaches the server once.
#[test]
fn an_edit_typed_while_a_device_with_offline_edits_joins_reaches_the_server_once() {
    with_test_types_on(
        be_block_client::Clock::manual(),
        |peer, shared, mut replicas| async move {
            let (block, base, connection, token, mut mirror) =
                text_typed_offline(&peer, &shared, &mut replicas, "base").await;
            let kept = match peer.save(block, &TextBlock::of("base!"), Some(base)).await {
                Ok(be_block_client::Saved::Kept(kept)) => kept,
                saved => panic!("the commit is kept offline: {saved:?}"),
            };
            replicas.moved_here(block, kept);

            peer.attach(connection, token)
                .await
                .expect("the device is connected again");
            replicas.reconnect((&peer, &shared));
            assert!(replicas.joining(), "the device joins");
            receive_frames(&shared, &mut replicas, block, 7, &mut mirror);
            type_at_start(&mut replicas, block, 7, &mut mirror, "d");
            step_until_replicas(&peer, &shared, &mut replicas, "joined", |replicas, _| {
                !replicas.joining() && replicas.status(block).is_some()
            })
            .await;
            drain_all(&peer, &shared, &mut replicas, block).await;
            let text = text_on_the_server(&peer, block).await;
            assert_eq!(
                (text.matches('d').count(), text.matches("cbabase").count()),
                (1, 1),
                "the server's head holds the fourth edit and the three, each once: {text:?}"
            );
            assert!(text.contains("base!"), "and the kept commit: {text:?}");
            let errors = std::mem::take(&mut shared.lock().unwrap().errors);
            assert!(errors.is_empty(), "{errors:?}");
        },
    );
}
