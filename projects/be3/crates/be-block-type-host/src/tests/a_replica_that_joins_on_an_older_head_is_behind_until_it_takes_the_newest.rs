use be_block_client::Saved;
use be_type_example_counter::CounterContent;

use super::*;

/// A session's journal starts from the head its last holder sealed, and a commit was written on
/// that since with no replica open: one that joins opens on the older head first. What lists the
/// block must not take that for its head, as what reads it then, a move to another branch say,
/// would read what it held before.
#[test]
fn a_replica_that_joins_on_an_older_head_is_behind_until_it_takes_the_newest() {
    with_test_types(async |peer, shared, mut replicas| {
        let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
        let ctx = (&peer, &shared);
        replicas.seal_later(block, true);
        let on = |replicas: &Replicas<Quiet>| {
            let joined = replicas.joined_blocks().contains(&block) && replicas.settled(block);
            replicas.status(block).filter(|_| joined)?.head
        };
        let sealed = |replicas: &Replicas<Quiet>, _: &_| on(replicas).is_some();
        step_until_replicas(&peer, &shared, &mut replicas, "sealed the edit", sealed).await;
        let older = on(&replicas);
        replicas.close(block);
        let closed = |replicas: &Replicas<Quiet>, _: &_| !replicas.is_open(block);
        step_until_replicas(&peer, &shared, &mut replicas, "closed", closed).await;

        let saved = peer.save(block, &CounterContent::default(), older).await;
        let Ok(Saved::Published(newest)) = saved else {
            panic!("the counter is saved: {saved:?}");
        };
        shared.lock().unwrap().heads.clear();
        let opened = replicas.open(ctx, block, CounterContent::CONTENT_TYPE, true);
        opened.await.expect("the counter opens again");
        let took = |replicas: &Replicas<Quiet>, _: &_| on(replicas) == Some(newest);
        step_until_replicas(&peer, &shared, &mut replicas, "took the newest", took).await;

        let heads = shared.lock().unwrap().heads.clone();
        assert!(
            heads.contains(&(older, true)),
            "it joined on the newest: {heads:?}"
        );
        assert!(!heads.contains(&(older, false)), "{heads:?}");
    });
}
