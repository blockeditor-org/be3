use super::*;
use be_type_example_counter::{Counter, CounterContent};

/// The commit of a head does not open, so nothing tells what it holds or goes on from. The blank
/// written over it is a block like any other all the same: it joins, takes edits, is saved, and
/// opens again offline with them, though its history stops at the damaged commit.
#[test]
fn a_head_whose_commit_does_not_open_is_reset_and_opens_again_offline() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = peer
            .create::<CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        peer.update_content::<CounterContent, _>(block, async |_| Ok(vec![Counter::add(8)]))
            .await
            .expect("the counter is written");
        let head = peer.remote_head(block).await.expect("the server answers");
        let head = head.expect("the block has a head");
        // As a process started now, which decoded none of it before it was damaged.
        let store = DEVICE_STORE.take().expect("a device signed in");
        damage(&store, head.hash());
        let starts = DEVICE_STARTS.take().expect("the test has a device");
        let config = starts().organization(Some(peer.organization()));
        drop(peer);
        let peer = Peer::connect(config, store).await;
        let peer = Arc::new(peer.expect("the device starts again"));
        listen(&peer);

        replicas
            .open((&peer, &shared), block, CounterContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        replicas.pump((&peer, &shared)).await;
        replicas.attach(block, 7, true);
        let what = "joined on the blank";
        heard_until(&peer, &shared, &mut replicas, what, |replicas| {
            let status = replicas.status(block);
            status.is_some_and(|status| status.head.is_some_and(|now| now != head))
                && replicas.joined_blocks().contains(&block)
        })
        .await;
        add_to_counter(&mut replicas, block, 7, 1);
        journaled_counting(&peer, &shared, &mut replicas, block, 1).await;
        let blank = replicas.status(block).and_then(|status| status.head);
        replicas.seal_later(block, true);
        let what = "saved the edit";
        heard_until(&peer, &shared, &mut replicas, what, |replicas| {
            let status = replicas.status(block);
            status.is_some_and(|status| status.head != blank && status.clean)
        })
        .await;
        drain_all(&peer, &shared, &mut replicas, block).await;
        assert_eq!(count_on_the_server(&peer, block).await, 1);
        add_to_counter(&mut replicas, block, 7, 2);
        journaled_counting(&peer, &shared, &mut replicas, block, 3).await;

        peer.detach();
        replicas.disconnected();
        let mut replicas = opened_after_a_crash(&peer, &shared, replicas, block).await;
        assert_eq!(counted(&peer, &shared, &mut replicas, block).await, 3);
    });
}
