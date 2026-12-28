use std::collections::VecDeque;

use be_sdk_api::ReplicaFrame;
use be_sdk_api::blocks::guest::Replica;
use be_sdk_api::ops::STREAM_WINDOW;
use be_sdk_api::ops::guest::oneshot;

use super::*;

fn relay(wire: &mut EditorWire, replica: OpId, source: &mut VecDeque<ReplicaFrame>) {
    while let Some(frame) = source.front() {
        if !wire.relay(replica, frame) {
            return;
        }
        source.pop_front();
    }
}

#[test]
fn a_replica_relay_waits_for_the_editors_credit_and_drops_nothing() {
    let mut holding = Holding::new();

    let received = Rc::new(RefCell::new(Vec::new()));
    let (go, reading) = oneshot::<()>();
    let kept = Rc::clone(&received);
    holding.under(|| {
        let replica = Replica::new(Uuid::from_bytes([2; 16]), Uuid::from_bytes([3; 16]));
        let mut frames = replica.frames();
        spawn(async move {
            reading.await;
            while let Some(frame) = frames.recv().await {
                kept.borrow_mut().push(frame.bytes.to_vec());
            }
            drop(replica);
        });
    });
    holding.exchange();
    let replica = holding
        .heard
        .iter()
        .find_map(|heard| match heard {
            EditorHeard::Blocks(blocks::Call::ReplicaNew { resource, .. }) => Some(resource.op()),
            _ => None,
        })
        .expect("the host heard the replica open");

    let total = STREAM_WINDOW as u8 * 3 + 1;
    let mut source: VecDeque<ReplicaFrame> = (0..total).map(|frame| vec![frame].into()).collect();
    relay(&mut holding.wire, replica, &mut source);
    assert_eq!(
        source.len(),
        total as usize - STREAM_WINDOW as usize,
        "the host stops taking from its source at a window ahead"
    );
    holding.exchange();
    relay(&mut holding.wire, replica, &mut source);
    assert_eq!(
        source.len(),
        total as usize - STREAM_WINDOW as usize,
        "an editor that takes nothing grants nothing"
    );

    go.send(());
    while !source.is_empty() {
        holding.exchange();
        let before = source.len();
        relay(&mut holding.wire, replica, &mut source);
        assert!(source.len() < before, "credit lets more through");
    }
    holding.exchange();
    assert_eq!(
        *received.borrow(),
        (0..total).map(|frame| vec![frame]).collect::<Vec<_>>(),
        "every frame arrives once, in order"
    );
}
