use std::sync::Arc;

use be_wasm_ops::open::{MethodNames, OpenOps};

use super::*;

/// The methods of the ops `ops` holds open, and of those awaited, by name.
fn named(ops: &OpenOps) -> (Vec<&'static str>, Vec<&'static str>) {
    let name = |(_, open): (u64, be_wasm_ops::open::Open)| {
        open.name.expect("every op left open is of the shelf")
    };
    let mut open: Vec<_> = ops.open().map(name).collect();
    let mut awaited: Vec<_> = ops.awaited().map(name).collect();
    open.sort();
    awaited.sort();
    (open, awaited)
}

/// Steps the guest, relaying the frames between it and its host either way through `ops`, and
/// through `nameless`, which knows no names; what the host heard.
fn relay(
    executor: &guest::Executor,
    host: &mut Connection,
    outbound: &mut Vec<Vec<u8>>,
    (ops, nameless): (&mut OpenOps, &mut OpenOps),
) -> Vec<Incoming> {
    let inbound = host.take_outbound();
    for frame in &inbound {
        ops.relayed(frame).unwrap();
        nameless.relayed(frame).unwrap();
    }
    executor.step(inbound, outbound).unwrap();
    for frame in outbound.drain(..) {
        ops.relayed(&frame).unwrap();
        nameless.relayed(&frame).unwrap();
        host.receive(&frame).unwrap();
    }
    std::iter::from_fn(|| host.next_event()).collect()
}

/// A host relaying the frames between two instances reads which ops either started are open,
/// from each `Start` until its `Complete`, and which of those are awaited: a call is, while a
/// `#[standing]` watch and a resource, open for as long as it lives, are not. Each op's kind is
/// its `Start` frame's own, so a relay that knows no names of the interface tells them apart
/// alike.
#[test]
fn a_relay_reads_which_ops_are_open_and_which_are_awaited() {
    let (executor, mut host, mut outbound) = guest_running(move || {
        guest::spawn(async move {
            let book = shelf::guest::Book::new("Dune".to_owned());
            let (cover, restocked) = (
                shelf::guest::cover("Dune".to_owned()),
                shelf::guest::restocked(0),
            );
            let _ = cover.await;
            let _ = restocked.await;
            std::future::pending::<()>().await;
            drop(book);
        });
    });
    let mut ops = OpenOps::new(Arc::new(MethodNames::of([shelf::METHODS])));
    let mut nameless = OpenOps::new(Arc::default());
    let awaited = |ops: &OpenOps| ops.awaited().map(|(op, _)| op).collect::<Vec<_>>();

    let heard = relay(
        &executor,
        &mut host,
        &mut outbound,
        (&mut ops, &mut nameless),
    );
    assert_eq!(
        named(&ops),
        (
            vec![
                "be3:interface-test/shelf#book.new",
                "be3:interface-test/shelf#cover",
                "be3:interface-test/shelf#restocked",
            ],
            vec!["be3:interface-test/shelf#cover"],
        ),
        "the guest's start, answered at once, is no longer open"
    );
    assert_eq!(awaited(&nameless), awaited(&ops));
    assert!(
        nameless.awaited_names()[0].1.starts_with("method 0x"),
        "an op of an interface the relay has no names of is named by its id"
    );

    let mut book = None;
    let mut restocked = None;
    for call in calls(&mut host, heard) {
        match call {
            Call::BookNew { resource, .. } => book = Some(resource),
            Call::Cover { reply, .. } => reply.send(&mut host, &Err(shelf::Missing::Unknown)),
            Call::Restocked { reply, .. } => restocked = Some(reply),
            call => panic!("the host was not asked for {call:?}"),
        }
    }
    relay(
        &executor,
        &mut host,
        &mut outbound,
        (&mut ops, &mut nameless),
    );
    assert_eq!(
        named(&ops),
        (
            vec![
                "be3:interface-test/shelf#book.new",
                "be3:interface-test/shelf#restocked",
            ],
            vec![],
        ),
        "once the call is answered, only standing ops are open"
    );
    assert_eq!(awaited(&nameless), awaited(&ops));

    restocked.unwrap().send(&mut host, &4);
    book.unwrap().end(&mut host);
    relay(
        &executor,
        &mut host,
        &mut outbound,
        (&mut ops, &mut nameless),
    );
    assert_eq!(named(&ops), (vec![], vec![]));
}
