use super::*;

/// Type, keep, crash, reopen, crash again, counting exactly what was made. The first process
/// submits "add 1", writing it and its submission ahead, and crashes while the relay holds that
/// submission on its way to the server. The second opens the block again, and before its replica
/// loads its editor adds 2, which the host keeps; it crashes there too. The third opens the block
/// on a fresh connection, and while its replica waits to load, the first process's submission
/// reaches the server late, from the connection the crash left behind, and is numbered. Given
/// both edits again once it loads, the replica finds "add 1" in the order under the id it was
/// kept with, and submits "add 2" alone: the tally counts 3, each edit once.
#[test]
fn an_edit_kept_across_two_crashes_lands_once_with_one_typed_before_its_replica_loaded() {
    use be_block_content::LiveEdit;
    use be_sdk_type_guest::editor::FromEditor;

    with_relayed_test_types(|peer, relay, shared, mut replicas| async move {
        let block = peer
            .create::<Tally>(BlockParent::Root)
            .await
            .expect("the tally is made");
        peer.save(block, &Tally::default(), None)
            .await
            .expect("the empty tally is published");
        replicas
            .open((&peer, &shared), block, Tally::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        while replicas.joining() {
            replicas.woken().await;
            replicas.pump((&peer, &shared)).await;
        }
        let editor = 7;
        let mut mirror = attach_mirror::<Tally>(&peer, &shared, &mut replicas, block, editor).await;

        // Type and keep: what this connection sends from now on waits at the relay, so the
        // server never answers the submission, which the host wrote ahead.
        relay.hold_requests(true);
        let heard = relay.heard();
        operate(&mut replicas, block, editor, &mut mirror, TallyOp::Add(1));
        pump_until(
            &peer,
            &shared,
            &mut replicas,
            "submitted add 1",
            |replicas| {
                replicas
                    .submissions_of(block)
                    .is_some_and(|(submitting, _, kept)| submitting == 1 && kept.len() == 1)
            },
        )
        .await;
        relay.heard_beyond(heard).await;
        let first = kept_of(&peer, block);
        assert_eq!(
            (first.0, first.1.len()),
            (1, 1),
            "add 1 is kept with the submission that holds it"
        );

        // Crash: only what the device wrote survives, and the submission lingers at the relay.
        drop(replicas);
        reconnect(&peer, &relay).await;

        // Reopen, and type before the replica loads.
        let mut replicas = Replicas::new(test_modules(be_block_client::Clock::real()).await);
        replicas.loads_held.send_replace(true);
        replicas
            .open((&peer, &shared), block, Tally::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        while replicas.joining() {
            replicas.woken().await;
            replicas.pump((&peer, &shared)).await;
        }
        replicas.attach(block, editor, true);
        replicas.relay_from_editor(
            block,
            editor,
            FromEditor::Operate {
                gesture: None,
                operation: Tally::encode_operation(&TallyOp::Add(2)),
            }
            .encode(),
            std::time::Instant::now(),
        );
        pump_until(&peer, &shared, &mut replicas, "kept add 2", |_| {
            kept_of(&peer, block).0 == 2
        })
        .await;
        assert!(
            replicas
                .status(block)
                .is_none_or(|status| status.undo.is_none()),
            "the replica has not loaded"
        );
        assert_eq!(
            kept_of(&peer, block).1,
            first.1,
            "the submission of add 1 is kept as it went"
        );

        // Crash again, before the replica loaded.
        drop(replicas);
        reconnect(&peer, &relay).await;

        // Reopen; while the replica waits to load, the first process's submission lands.
        let mut replicas = Replicas::new(test_modules(be_block_client::Clock::real()).await);
        replicas.loads_held.send_replace(true);
        replicas
            .open((&peer, &shared), block, Tally::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        while replicas.joining() {
            replicas.woken().await;
            replicas.pump((&peer, &shared)).await;
        }
        let before = heard_entries_of(&peer, block);
        relay.hold_requests(false);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "heard the late add 1 numbered",
            |_, _| heard_entries_of(&peer, block) > before,
        )
        .await;
        replicas.loads_held.send_replace(false);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "settled both edits",
            |replicas, _| {
                replicas.status(block).is_some_and(|status| {
                    status.undo.is_some()
                        && status.journaled
                        && status.taken >= 2
                        && status.journaled_taken == status.taken
                }) && replicas
                    .submissions_of(block)
                    .is_some_and(|(submitting, ..)| submitting == 0)
            },
        )
        .await;
        let bytes = replicas
            .content((&peer, &shared), block)
            .await
            .expect("the tally is open");
        let tally = Tally::decode(&bytes).expect("the tally decodes");
        assert_eq!(tally.count, 3, "each edit landed once");
        let errors = std::mem::take(&mut shared.lock().unwrap().errors);
        assert!(errors.is_empty(), "{errors:?}");
    });
}

/// How many local edits the host keeps of `block`, and the submissions it keeps.
fn kept_of(peer: &Peer<MemoryStore>, block: Uuid) -> (usize, Vec<be_block_client::KeptSubmission>) {
    match peer.open_edits(block) {
        Some((_, Ok((edits, submissions)))) => (edits.len(), submissions),
        _ => (0, Vec::new()),
    }
}

/// The device as a process started after a crash finds it: connected anew through the relay,
/// the connection before left to the relay.
async fn reconnect(peer: &Peer<MemoryStore>, relay: &be_block_fault_relay::Relay) {
    peer.detach();
    let (connection, _) = be_block_client::Connection::connect(
        &be_block_client::socket_url(&relay.url()),
        &be_block_client::Clock::real(),
        &Credentials::Token(peer.token()),
    )
    .await
    .expect("the device connects again");
    peer.attach(connection, peer.token())
        .await
        .expect("the device signs in again");
}
