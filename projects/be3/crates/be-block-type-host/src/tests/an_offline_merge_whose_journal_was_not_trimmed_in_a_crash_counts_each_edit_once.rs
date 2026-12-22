use super::*;

/// A counter is renamed offline over edits no seal holds, and its replica's merge of the two is
/// kept, but the crash comes before this device's journal starts from the merge. Opened again on
/// the commit under it, the replica takes what the merge went over, a stash marked as a seal
/// is, and the next edit goes on from there: each counts once here and on the server.
#[test]
fn an_offline_merge_whose_journal_was_not_trimmed_in_a_crash_counts_each_edit_once() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let (connection, token) = (peer.connection(), peer.token());
        peer.detach();
        replicas.disconnected();
        add_to_counter(&mut replicas, block, 7, 4);
        journaled_through(&peer, &shared, &mut replicas, block, 3).await;
        // The rename goes on the seal.
        sealed_as_it_dropped(&peer, &shared, &mut replicas, block).await;
        let before = peer.sealed_journal(block).expect("a journal is kept");
        peer.define(block, |held| {
            held.defined
                .extend(be_block_content::BlockMetadata::named("Renamed").defined);
        })
        .await
        .expect("the counter is renamed offline");
        let renamed = peer.local_head(block).expect("the rename is a commit");
        replicas.moved_here(block, renamed);
        let sealed = replicas
            .status(block)
            .and_then(|status| status.head)
            .expect("the replica is on a seal");
        journal_moved_on(&peer, &shared, &mut replicas, block, sealed).await;
        peer.keep_journal(block, &before)
            .expect("the journal is as it was before the merge");

        let mut replicas = opened_after_a_crash(&peer, &shared, replicas, block).await;
        add_to_counter(&mut replicas, block, 7, 8);
        journaled_counting(&peer, &shared, &mut replicas, block, 15).await;
        peer.attach(connection, token)
            .await
            .expect("the device is connected again");
        rejoined_counting(&peer, &shared, &mut replicas, block, 15).await;
    });
}
