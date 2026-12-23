use be_type_text::TextBlock;

use super::*;

/// Three edits typed offline are sealed there, and another device's edit reached the server
/// first: a drain merges the two, and the replica, still in its made-up session, takes the merge
/// as its head. The publish that does so is still on its way from the module (held) as the
/// replica joins the live session. Heard only then, it starts no journal of the server's: it
/// counts numbers this device gave, which the server's order never reaches, so the opening the
/// join made would wait for those entries, and the server refuse its merge for lacking them.
#[test]
fn a_merge_of_a_made_up_session_heard_after_it_joined_leaves_the_servers_journal() {
    with_another_device_on(
        be_block_client::Clock::manual(),
        |peer, laptop, shared, mut replicas| async move {
            let (block, base, connection, token, _) =
                text_typed_offline(&peer, &shared, &mut replicas, "one\n\n\ntwo").await;
            replicas.seal_later(block, true);
            pump_until(
                &peer,
                &shared,
                &mut replicas,
                "sealed offline",
                |replicas| replicas.status(block).is_some_and(|status| status.clean),
            )
            .await;
            match laptop
                .save(block, &TextBlock::of("one\n\n\ntwo!"), Some(base))
                .await
            {
                Ok(be_block_client::Saved::Published(_)) => {}
                saved => panic!("the laptop's edit publishes: {saved:?}"),
            }

            peer.attach(connection, token)
                .await
                .expect("the device is connected again");
            replicas.hold_calls(crate::replicas::HeldCall::Publish, 1);
            drain_all(&peer, &shared, &mut replicas, block).await;
            pump_until(
                &peer,
                &shared,
                &mut replicas,
                "held the publish that takes the merge",
                |replicas| replicas.held_calls() == 1,
            )
            .await;
            replicas.reconnect((&peer, &shared));
            step_until_replicas(&peer, &shared, &mut replicas, "rejoined", |replicas, _| {
                !replicas.joining()
            })
            .await;
            replicas.release_calls((&peer, &shared)).await;

            let head = peer.remote_head(block).await.expect("the server answers");
            heard_until(
                &peer,
                &shared,
                &mut replicas,
                "took the merge as its head",
                |replicas| {
                    replicas
                        .status(block)
                        .is_some_and(|status| status.head == head && status.clean)
                },
            )
            .await;
            assert_eq!(
                text_of(&peer, &shared, &mut replicas, block).await,
                "cbaone\n\n\ntwo!",
                "it shows both devices' edits"
            );
        },
    );
}
