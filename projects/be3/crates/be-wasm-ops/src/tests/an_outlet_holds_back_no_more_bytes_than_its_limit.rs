use super::*;

#[test]
fn an_outlet_holds_back_no_more_bytes_than_its_limit() {
    let mut guest = Connection::new(Side::Guest);
    let mut host = Connection::new(Side::Host);
    let op = guest.start(None, method("test#items"), Carried::of(&()));
    deliver(&mut guest, &mut host);
    events(&mut host);
    let item = vec![7u8; STREAM_WINDOW_BYTES as usize];
    let held = encode(&item).len();
    let mut items = Outlet::<Vec<u8>>::new(Producer::new(op), 64, 2 * held);
    items
        .send(&mut host, &item)
        .expect("the window takes the first item");
    items.send(&mut host, &item).expect("one is held back");
    items
        .send(&mut host, &item)
        .expect("a second reaches the limit");
    assert_eq!(items.send(&mut host, &item), Err(WouldBlock));
    deliver(&mut host, &mut guest);
    events(&mut guest);
    guest.credit(op, 1, held as u64);
    deliver(&mut guest, &mut host);
    events(&mut host);
    items.credited(&mut host);
    items
        .send(&mut host, &item)
        .expect("an item sent on credit no longer counts");
}
