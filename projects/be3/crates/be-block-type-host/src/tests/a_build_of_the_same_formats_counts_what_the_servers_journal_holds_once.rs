use super::*;

/// A counter's second edit is in the server's journal, and no seal holds it, as its device is
/// updated: the counter's type is other code (its module as wasm, where it ran in process) that
/// reads and writes the same formats. It replays the journal: the edit counts once, the next one
/// too, and nobody is told of a loss.
#[test]
fn a_build_of_the_same_formats_counts_what_the_servers_journal_holds_once() {
    with_test_types_on(
        be_block_client::Clock::manual(),
        |peer, shared, mut replicas| async move {
            let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
            peer.connection()
                .leave_session(block)
                .await
                .expect("the stopped device leaves");

            COUNTER_IN_WASM.set(true);
            let mut replicas = opened_after_a_crash(&peer, &shared, replicas, block).await;
            COUNTER_IN_WASM.set(false);
            journaled_counting(&peer, &shared, &mut replicas, block, 3).await;
            add_to_counter(&mut replicas, block, 7, 10);
            journaled_counting(&peer, &shared, &mut replicas, block, 13).await;
            replicas.seal_later(block, true);
            rejoined_counting(&peer, &shared, &mut replicas, block, 13).await;
            assert_nothing_lost(&shared, &replicas, block);
        },
    );
}
