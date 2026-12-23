use super::*;

/// A seal of edits the server's journal holds is taken back, as the server refused it, and the
/// replica rejoins to open on the server's head. The edits are in no commit then, so the replica
/// counts as unsealed from when it hears of it, through the rejoin, until it sealed them again:
/// the device never looks in step without them. It does not send the same seal once more, which
/// would be refused again, but one with the next edit, which may pass.
#[test]
fn a_replica_whose_seal_is_taken_back_counts_as_unsealed_and_seals_again_with_the_next_edit() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let on = peer.local_head(block);
        replicas.keep_all((&peer, &shared)).await;
        replicas.pump((&peer, &shared)).await;
        let kept = peer.pending_commits(block);
        let [seal] = kept[..] else {
            panic!("one seal waits: {kept:?}");
        };
        assert_eq!(replicas.counts().0, [], "the seal holds every edit");

        let refused = Err(ClientError::Refused(
            be_block_protocol::ErrorCode::InvalidRequest,
            "a test".to_owned(),
        ));
        assert!(
            peer.take_back_refused(block, seal, &refused)
                .expect("the seal is taken back"),
            "the server's journal holds its edits"
        );
        assert_eq!(peer.local_head(block), on);
        replicas.hold_rejoins(true);
        let commits = crate::replicas::refused_commits(&peer, block);
        replicas.drained((&peer, &shared), block, true, commits);
        assert_eq!(
            replicas.counts().0.len(),
            1,
            "it rejoins, its edit unsealed"
        );
        heard_until(
            &peer,
            &shared,
            &mut replicas,
            "held the rejoin's answer",
            |replicas| replicas.rejoin_parked(block),
        )
        .await;
        replicas.flushed(false);
        assert_eq!(replicas.counts().0.len(), 1, "it waits to join");

        replicas.hold_rejoins(false);
        let unsealed = |replicas: &Replicas<Quiet>| {
            assert_eq!(
                peer.local_head(block),
                on,
                "the seal the server refused is not made again"
            );
            let unsealed = replicas.counts().0;
            assert_eq!(
                unsealed.len(),
                1,
                "no commit holds the edit, so it is unsealed"
            );
            !unsealed[0].leaving && !unsealed[0].joining && !unsealed[0].owes_seal
        };
        pump_until(
            &peer,
            &shared,
            &mut replicas,
            "heard that the seal would be refused again",
            unsealed,
        )
        .await;

        add_to_counter(&mut replicas, block, 7, 4);
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "sealed the edits together",
            |_, _| peer.local_head(block) != on,
        )
        .await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 7);
    });
}
