use be_type_example_counter::CounterContent;

use super::*;

/// An edit refused for a key this device lacks waits for it. The person is told once it waited
/// longer than a change of keys takes, and not again though keys come that are not the one, until
/// it goes. One that goes sooner is told of never, nor is one while the device is offline, whose
/// time does not count: a replica that joins again gives its edits again, and none waits as before,
/// but anew if the join fails for the key too.
#[test]
fn an_edit_that_waits_long_for_a_key_is_told_of_once_until_it_comes() {
    let clock = be_block_client::Clock::manual();
    with_test_types_on(clock.clone(), |peer, shared, mut replicas| async move {
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        while replicas.joining() {
            step(&peer, &shared, &mut replicas).await;
        }
        replicas.attach(block, 7, true);
        let locked = || Some(ClientError::Locked(Uuid::nil()));
        let refused = |_: &Replicas<Quiet>, shared: &Arc<Mutex<Quiet>>| {
            shared.lock().unwrap().locked.contains(&block)
        };
        let told = || shared.lock().unwrap().keyless.clone();
        let pass = |seconds| clock.advance(std::time::Duration::from_secs(seconds));

        replicas.failing_submit = locked();
        add_to_counter(&mut replicas, block, 7, 1);
        step_until_replicas(&peer, &shared, &mut replicas, "refused it", refused).await;
        pass(9);
        replicas.keys_late((&peer, &shared));
        assert_eq!(told(), [Uuid::nil(); 0]);
        replicas.unlock((&peer, &shared)).await;
        assert_eq!(replicas.keys_late_at(&peer), None, "it went");

        replicas.failing_submit = locked();
        add_to_counter(&mut replicas, block, 7, 2);
        step_until_replicas(&peer, &shared, &mut replicas, "refused it", refused).await;
        pass(9);
        replicas.failing_submit = locked();
        replicas.unlock((&peer, &shared)).await;
        pass(1);
        assert_eq!(replicas.keys_late_at(&peer), Some(clock.now()));
        replicas.keys_late((&peer, &shared));
        assert_eq!(told(), [block], "it waited since it was first refused");
        assert_eq!(replicas.keys_late_at(&peer), None, "it is told");
        replicas.failing_submit = locked();
        replicas.unlock((&peer, &shared)).await;
        pass(60);
        replicas.keys_late((&peer, &shared));
        assert_eq!(told(), [block], "once");
        replicas.unlock((&peer, &shared)).await;
        assert_eq!(told(), [Uuid::nil(); 0]);
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 3);

        replicas.failing_submit = locked();
        add_to_counter(&mut replicas, block, 7, 4);
        step_until_replicas(&peer, &shared, &mut replicas, "refused it", refused).await;
        let (connection, token) = (peer.connection(), peer.token());
        peer.detach();
        replicas.disconnected();
        // Numbered by this device, the edit is in a commit now.
        pump_until(&peer, &shared, &mut replicas, "numbered it", |replicas| {
            replicas
                .status(block)
                .is_some_and(|status| status.journaled)
        })
        .await;
        replicas.seal_later(block, false);
        pump_until(&peer, &shared, &mut replicas, "sealed it", |replicas| {
            replicas.status(block).is_some_and(|status| status.clean)
        })
        .await;
        pass(60);
        assert_eq!(replicas.keys_late_at(&peer), None);
        replicas.keys_late((&peer, &shared));
        assert_eq!(told(), [Uuid::nil(); 0]);

        peer.attach(connection, token)
            .await
            .expect("the device is connected again");
        drain_all(&peer, &shared, &mut replicas, block).await;
        shared.lock().unwrap().locked.clear();
        replicas.failing_joins = Some(|| ClientError::Locked(Uuid::nil()));
        replicas.reconnect((&peer, &shared));
        step_until_replicas(&peer, &shared, &mut replicas, "refused the join", refused).await;
        replicas.keys_late((&peer, &shared));
        assert_eq!(told(), [Uuid::nil(); 0], "what it waited offline");
        pass(10);
        replicas.keys_late((&peer, &shared));
        assert_eq!(told(), [block], "the join failed for the key too");
        replicas.failing_joins = None;
        replicas.unlock((&peer, &shared)).await;
        joins_once_sent(&peer, &shared, &mut replicas, block).await;
        joined(&peer, &shared, &mut replicas).await;
        journaled_counting(&peer, &shared, &mut replicas, block, 7).await;

        shared.lock().unwrap().locked.clear();
        replicas.failing_submit = locked();
        add_to_counter(&mut replicas, block, 7, 8);
        step_until_replicas(&peer, &shared, &mut replicas, "refused it", refused).await;
        pass(10);
        replicas.keys_late((&peer, &shared));
        assert_eq!(told(), [block]);
        replicas.rejoin_block((&peer, &shared), block);
        journaled_counting(&peer, &shared, &mut replicas, block, 15).await;
        assert_eq!(
            told(),
            [Uuid::nil(); 0],
            "it went as the block joined again"
        );
    });
}
