use be_sdk_api::blocks::guest::Replica;
use be_sdk_api::ops::OpError;

use super::*;

#[test]
fn a_frame_sent_to_a_replica_is_answered_once_the_host_takes_it_in() {
    let mut holding = Holding::new();

    let answers = Rc::new(RefCell::new(Vec::new()));
    let told = Rc::clone(&answers);
    let held = Rc::new(RefCell::new(None));
    let keeping = Rc::clone(&held);
    holding.under(|| {
        let replica = Replica::new(Uuid::from_bytes([2; 16]), Uuid::from_bytes([3; 16]));
        let first = replica.send(vec![1].into());
        let second = replica.send(vec![2].into());
        *keeping.borrow_mut() = Some(replica);
        spawn(async move {
            let first = first.await;
            told.borrow_mut().push(first);
            let second = second.await;
            told.borrow_mut().push(second);
        });
    });
    holding.heard.clear();
    holding.exchange();
    let sends: Vec<OpId> = holding
        .heard
        .iter()
        .filter_map(|heard| match heard {
            EditorHeard::Blocks(blocks::Call::ReplicaSend { reply, .. }) => Some(reply.op()),
            _ => None,
        })
        .collect();
    assert_eq!(sends.len(), 2, "the host hears both frames in order");
    assert!(
        answers.borrow().is_empty(),
        "nothing is answered before it is taken in"
    );

    holding.wire.accepted(sends[0]);
    holding.exchange();
    assert_eq!(*answers.borrow(), [Ok(())], "the first frame was taken in");

    held.borrow_mut().take();
    holding.exchange();
    holding.wire.accepted(sends[1]);
    holding.exchange();
    assert_eq!(
        *answers.borrow(),
        [Ok(()), Err(OpError::Canceled)],
        "a frame still waiting when its replica closes ends canceled, once"
    );
}
