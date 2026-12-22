use super::*;

/// A holder merges another device's rename with an edit the order holds and no seal does, and
/// stops before the reload that follows the merge is submitted: the server's head holds the edit
/// and its journal, on the commit under the merge, does too. Opened again, the replica takes what
/// the merge went over, a stash marked as a seal is, and counts the edit once.
#[test]
fn a_merge_whose_reload_was_lost_in_a_crash_counts_each_edit_once() {
    with_another_device_on(
        be_block_client::Clock::manual(),
        |peer, laptop, shared, mut replicas| async move {
            let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
            replicas.hold_calls(crate::replicas::HeldCall::Submit, 1);
            laptop
                .define(block, |held| {
                    held.defined
                        .extend(be_block_content::BlockMetadata::named("Renamed").defined);
                })
                .await
                .expect("the laptop renames the counter");
            let renamed = laptop
                .remote_head(block)
                .await
                .expect("the server answers")
                .expect("the counter has a head");
            replicas.heard_head((&peer, &shared), block, renamed);
            pump_until(
                &peer,
                &shared,
                &mut replicas,
                "merged the rename",
                |replicas| replicas.held_calls() == 1,
            )
            .await;
            peer.connection()
                .leave_session(block)
                .await
                .expect("the stopped device leaves");
            let mut replicas = opened_after_a_crash(&peer, &shared, replicas, block).await;
            rejoined_counting(&peer, &shared, &mut replicas, block, 3).await;
        },
    );
}
