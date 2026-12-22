use std::{cell::RefCell, rc::Rc};

use super::*;

/// A guest may keep a resource whose op the other side ended, and call it: nobody serves the call
/// any more, so the guest sends nothing, and it fails as the resource did, or canceled if that
/// ended without failing.
#[test]
fn a_call_under_an_op_that_ended_is_refused_by_the_guest_itself() {
    let kept = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::clone(&kept);
    let executor = guest::Executor::new(Box::new(move |_, _| {
        for _ in 0..2 {
            let resource = guest::open(method("test#resource"), &());
            opened.borrow_mut().push(resource);
        }
        guest::Serve::Done(Outcome::returned_as::<wire::Plain, _>(&()))
    }));
    let mut host = Connection::new(Side::Host);
    host.start(None, method("test#run"), encode(&()));
    let mut outbound = Vec::new();
    executor.step(host.take_outbound(), &mut outbound).unwrap();
    for frame in outbound.drain(..) {
        host.receive(&frame).unwrap();
    }
    let ops: Vec<OpId> = kept.borrow().iter().map(guest::Resource::op).collect();
    host.complete(ops[0], Outcome::Err(OpError::Denied));
    host.complete(ops[1], Outcome::ended());
    executor.step(host.take_outbound(), &mut outbound).unwrap();
    assert!(outbound.is_empty());

    let answers = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&answers);
    executor.enter(|| {
        guest::spawn(async move {
            for op in ops {
                let call = || guest::call::<(), wire::Plain, _>(method("test#call"), &());
                let answer = guest::with_parent(op, call).await;
                heard.borrow_mut().push(answer);
            }
        });
    });
    executor.step(Vec::new(), &mut outbound).unwrap();
    assert_eq!(
        *answers.borrow(),
        [Err(OpError::Denied), Err(OpError::Canceled)]
    );
    assert!(outbound.is_empty(), "the guest sent {outbound:?}");
}
