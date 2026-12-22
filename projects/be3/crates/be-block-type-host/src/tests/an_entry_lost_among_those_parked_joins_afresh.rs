use super::*;

/// Of two edits numbered while a rejoin is on its way, the connection loses the first. The replica
/// takes neither past the gap, and joins afresh at once, as it does when an entry heard live
/// comes past one: left there, it showed neither until another entry came.
#[test]
fn an_entry_lost_among_those_parked_joins_afresh() {
    with_another_device_on(
        be_block_client::Clock::manual(),
        |peer, laptop, shared, mut replicas| async move {
            let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
            rejoin_and_hold(&peer, &shared, &mut replicas, block).await;
            add_on_the_laptop(&Arc::new(laptop), block, &[4, 8]).await;
            heard_until(
                &peer,
                &shared,
                &mut replicas,
                "parked the laptop's edit",
                |replicas| replicas.entries_parked(block) == 2,
            )
            .await;
            replicas.lose_a_parked_entry(block);
            replicas.hold_rejoins(false);
            journaled_counting(&peer, &shared, &mut replicas, block, 15).await;
            rejoined_counting(&peer, &shared, &mut replicas, block, 15).await;
        },
    );
}
