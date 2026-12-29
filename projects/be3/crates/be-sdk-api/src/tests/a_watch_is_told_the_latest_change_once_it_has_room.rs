use super::*;
use crate::ops::{Carried, Connection, Incoming, Method, OpKind, Side};

/// What `from` has sent reaches `to`.
fn pass(from: &mut Connection, to: &mut Connection) {
    for frame in from.take_outbound() {
        to.receive(&frame).unwrap();
    }
}

fn told(guest: &mut Connection) -> Vec<u32> {
    std::iter::from_fn(|| guest.next_event())
        .filter_map(|event| match event {
            Incoming::Yielded { item, .. } => Some(crate::ops::decode(&item).unwrap()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_watch_is_told_the_latest_change_once_it_has_room() {
    let mut guest = Connection::new(Side::Guest);
    let mut host = Connection::new(Side::Host);
    let watching = Method {
        id: 1,
        name: "a watch",
        op: OpKind::Watched,
    };
    let op = guest.start(None, watching, Carried::default());
    pass(&mut guest, &mut host);
    let mut watch = Watch::<u32>::default();
    watch.change(&mut host, |_| 1);
    watch.opened(&mut host, op);
    watch.change(&mut host, |_| 2);
    watch.change(&mut host, |held| held.unwrap_or_default() + 1);
    pass(&mut host, &mut guest);
    assert_eq!(told(&mut guest), [1], "it has room for one");

    guest.credit(op, 1, 1);
    pass(&mut guest, &mut host);
    assert!(watch.has_room(&host));
    watch.tell(&mut host);
    pass(&mut host, &mut guest);
    assert_eq!(told(&mut guest), [3], "what came meanwhile is told as one");
}
