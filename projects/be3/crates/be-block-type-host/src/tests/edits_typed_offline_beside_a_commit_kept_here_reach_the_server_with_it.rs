use be_type_text::TextBlock;

use super::*;

/// Three edits typed offline, and a commit this device kept on the block's head meanwhile, which
/// its replica reconciles with as it reconnects: the merge of the two holds the edits, and both
/// reach the server.
#[test]
fn edits_typed_offline_beside_a_commit_kept_here_reach_the_server_with_it() {
    with_test_types_on(
        be_block_client::Clock::manual(),
        |peer, shared, mut replicas| async move {
            let (block, base, connection, token, _) =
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
            step_until_replicas(&peer, &shared, &mut replicas, "joined", |replicas, _| {
                !replicas.joining() && replicas.status(block).is_some()
            })
            .await;

            drain_all(&peer, &shared, &mut replicas, block).await;
            let text = text_on_the_server(&peer, block).await;
            assert_eq!(
                text.matches("cbabase").count(),
                1,
                "the server's head holds the three edits once: {text:?}"
            );
            assert!(text.contains("base!"), "and the kept commit: {text:?}");
            let errors = std::mem::take(&mut shared.lock().unwrap().errors);
            assert!(errors.is_empty(), "{errors:?}");
        },
    );
}
