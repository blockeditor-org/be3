use super::*;
use be_type_example_counter::{Counter, CounterContent};

/// The server rejects an open replica's seal for the head another device wrote, and the outbox's
/// drain merges the two before that is heard. The seal leaves the outbox, the merge holding it
/// still, so the replica counts its edit as sealed; then the server takes the merge no more than
/// the seal, refused for good or rejected for a newer head. The replica opens on the server's
/// head, and the edit its journal holds goes in the next seal, rather than be dropped as part of
/// a head the server went on from.
#[test]
fn a_seal_that_left_the_outbox_before_its_merge_was_taken_back_is_not_taken_for_sent() {
    for refused in [true, false] {
        merged_then_taken_back(refused);
    }
}

fn merged_then_taken_back(refused: bool) {
    with_another_device(|peer, phone, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let on = peer.local_head(block);
        replicas.keep_all((&peer, &shared)).await;
        replicas.pump((&peer, &shared)).await;
        let kept = peer.pending_commits(block);
        let [seal] = kept[..] else {
            panic!("one seal waits: {kept:?}");
        };

        // Twice, so that the server thins the first away: no history says what the head went from.
        for by in [4, 8] {
            phone
                .update_content::<CounterContent, _>(block, async |_| Ok(vec![Counter::add(by)]))
                .await
                .expect("the other device writes a head");
        }
        let theirs = peer
            .remote_head(block)
            .await
            .expect("the server answers")
            .expect("the counter has a head");
        let manifest = peer
            .load_head(block, theirs)
            .await
            .expect("the head is read")
            .manifest;
        let merge = be_block_client::Write::written(manifest, Some(theirs))
            .merging(on, seal)
            .journaled(true);
        let Ok(be_block_client::Sealed::Sealed(merge)) = peer.seal(block, merge).await else {
            panic!("the merge is sealed");
        };
        peer.withdraw(block, seal, on)
            .expect("the rejected seal leaves the outbox");
        if refused {
            let refused = Err(ClientError::Refused(
                be_block_protocol::ErrorCode::InvalidRequest,
                "a test".to_owned(),
            ));
            assert!(
                peer.take_back_refused(block, merge, &refused)
                    .expect("the merge is taken back"),
                "the server's journal holds its edits"
            );
        } else {
            // Its head goes back on what it was made on, as `Peer::write` has it.
            peer.withdraw(block, merge, Some(seal))
                .expect("the rejected merge leaves the outbox");
        }
        assert_eq!(peer.pending_commits(block), []);
        assert_eq!(
            peer.left_head(block, seal),
            on,
            "the server never took the seal"
        );

        let commits = crate::replicas::unsent_commits(&peer, block);
        replicas.drained((&peer, &shared), block, refused, commits);
        replicas.heard_head((&peer, &shared), block, theirs);
        pump_until(
            &peer,
            &shared,
            &mut replicas,
            "sealed the edit on the server's head",
            |replicas| {
                let status = replicas.status(block);
                let sealed = peer.known_remote_head(block) != Some(theirs);
                assert!(
                    sealed
                        || status.is_none_or(|status| status.head != Some(theirs) || !status.clean),
                    "the edit was dropped as the head's"
                );
                sealed
            },
        )
        .await;
        assert_eq!(count_on_the_server(&peer, block).await, 15);
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 15);
    });
}
