use super::*;

/// The server refuses a rejoin as this account lost the block, before this device hears that it
/// did, and the account has it back before the next: what this device knows of the block never
/// changes, so nothing but its replica's timer makes the join again.
#[test]
fn a_join_refused_while_the_block_seems_viewable_is_made_again() {
    let clock = be_block_client::Clock::manual();
    with_test_types_on(clock.clone(), |peer, shared, mut replicas| async move {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        replicas.failing_joins = Some(lost_access);
        replicas.rejoin_block((&peer, &shared), block);
        join_failed(&peer, &shared, &mut replicas).await;
        replicas.failing_joins = None;
        joins_again_after(&peer, &shared, &mut replicas, &clock, 5).await;
        add_to_counter(&mut replicas, block, 7, 4);
        journaled_counting(&peer, &shared, &mut replicas, block, 7).await;
    });
}
