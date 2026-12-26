use crate::open::{MethodNames, OpenOps};

use super::*;

/// What a guest tells is no op of either side's: nothing is served, nothing is open and no answer
/// goes back, so telling costs the guest no step of its own.
#[test]
fn a_guest_that_tells_its_host_is_answered_nothing() {
    let told = Method {
        op: OpKind::Told,
        ..method("test#note")
    };
    let executor = guest::Executor::new(Box::new(|_, _| {
        guest::Serve::Done(Outcome::Err(OpError::Unsupported))
    }));
    executor.enter(|| guest::tell(told, &7_u8));
    let mut host = Connection::new(Side::Host);
    let mut open = OpenOps::new(MethodNames::installed());
    let mut outbound = Vec::new();
    executor.step(Vec::new(), &mut outbound).unwrap();
    for frame in outbound.drain(..) {
        open.relayed(&frame).unwrap();
        host.receive(&frame).unwrap();
    }
    let received = events(&mut host);
    let [Incoming::Started(noted)] = received.as_slice() else {
        panic!("the host heard what it was told and nothing else, got {received:?}");
    };
    assert!(!host.live(noted.op), "nobody waits for it");
    assert_eq!(open.awaited().count(), 0);
    host.complete(noted.op, Outcome::returned(&()));
    assert!(!host.has_outbound(), "even answered, it hears nothing");
}
