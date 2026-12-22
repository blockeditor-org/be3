use be_type_text::{TextBlock, TextContent};

use super::*;

/// As `an_edit_typed_while_a_reload_of_the_replicas_own_is_on_its_way_reaches_the_server_once`,
/// then this device types on and so does another: the replica joined on the server's order, not
/// on the numbers only this device gave, so it passes over nothing the server numbers next, and
/// the server's head holds all of it once.
#[test]
fn what_two_devices_type_after_a_rejoin_that_took_an_edit_numbered_here_reaches_the_server_once() {
    with_another_device_on(
        be_block_client::Clock::manual(),
        |peer, laptop, shared, mut replicas| async move {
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
            step_until_replicas(
                &peer,
                &shared,
                &mut replicas,
                "owed no seal with the edits unsealed while joining",
                |replicas, _| {
                    replicas.joining()
                        && replicas.status(block).is_some_and(|status| {
                            status.journaled_taken > status.sealed_taken && !status.owes_seal
                        })
                },
            )
            .await;
            receive_frames(&shared, &mut replicas, block, 7, &mut mirror);
            type_at_start(&mut replicas, block, 7, &mut mirror, "d");
            listen(&peer);
            joined_after_a_drain(&peer, &shared, &mut replicas, block).await;
            assert!(
                peer.sealed_journal(block)
                    .is_none_or(|journal| journal.entries.iter().all(|e| e.received.is_some())),
                "it joined with nothing only this device numbered"
            );

            let laptop = Arc::new(laptop);
            let theirs = Arc::new(Mutex::new(Quiet::default()));
            let mut laptops = Replicas::new(test_modules(be_block_client::Clock::manual()).await);
            laptops
                .open((&laptop, &theirs), block, TextContent::CONTENT_TYPE, true)
                .await
                .expect("the laptop opens the text");
            while laptops.joining() {
                laptops.woken().await;
                laptops.pump((&laptop, &theirs)).await;
            }
            let mut seen =
                attach_mirror::<TextContent>(&laptop, &theirs, &mut laptops, block, 9).await;
            for word in ["x", "y"] {
                type_at_start(&mut laptops, block, 9, &mut seen, word);
                laptops.pump((&laptop, &theirs)).await;
            }
            // Kept while the laptop is stepped, or this device would miss what it types.
            let events = EVENTS.take();
            step_until_replicas(
                &laptop,
                &theirs,
                &mut laptops,
                "had the laptop's edits numbered",
                |_, _| heard_entries_of(&laptop, block) >= 2,
            )
            .await;
            EVENTS.set(events);
            step_until_replicas(&peer, &shared, &mut replicas, "heard the laptop", |_, _| {
                heard_entries_of(&peer, block) >= 2
            })
            .await;
            receive_frames(&shared, &mut replicas, block, 7, &mut mirror);
            type_at_start(&mut replicas, block, 7, &mut mirror, "e");
            step_until_replicas(
                &peer,
                &shared,
                &mut replicas,
                "had its own edit numbered",
                |_, _| heard_entries_of(&peer, block) >= 3,
            )
            .await;
            let text = text_of(&peer, &shared, &mut replicas, block).await;
            for word in ["d", "x", "y"] {
                assert!(text.contains(word), "{word} is shown here: {text:?}");
            }
            replicas.seal((&peer, &shared), block, true).await;
            step_until_replicas(&peer, &shared, &mut replicas, "sealed", |replicas, _| {
                replicas.status(block).is_some_and(|status| status.clean)
            })
            .await;
            drain_all(&peer, &shared, &mut replicas, block).await;
            let text = text_on_the_server(&peer, block).await;
            // The merge's conflict markers have none of these letters but in "local" and
            // "remote", which "e" is counted beside.
            assert_eq!(
                ["d", "x", "y", "cbabase"].map(|word| text.matches(word).count()),
                [1, 1, 1, 1],
                "each is there once: {text:?}"
            );
            assert_eq!(
                text.replace("remote", "")
                    .replace("base", "")
                    .matches('e')
                    .count(),
                1,
                "and what was typed last: {text:?}"
            );
            let errors = std::mem::take(&mut shared.lock().unwrap().errors);
            assert!(errors.is_empty(), "{errors:?}");
        },
    );
}
