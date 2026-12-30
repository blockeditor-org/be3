use super::*;

#[test]
fn an_outlet_holds_back_what_it_cannot_send_and_fails_when_full() {
    let mut guest = Connection::new(Side::Guest);
    let mut host = Connection::new(Side::Host);
    let op = guest.start(None, method("test#numbers"), Carried::of(&()));
    deliver(&mut guest, &mut host);
    events(&mut host);
    let mut numbers = Outlet::<u32>::new(Producer::new(op), 2, usize::MAX);
    for number in 0..STREAM_WINDOW + 2 {
        numbers.send(&mut host, &number).unwrap();
    }
    assert!(
        numbers.send(&mut host, &0).is_err(),
        "a full queue refuses more"
    );
    deliver(&mut host, &mut guest);
    assert_eq!(events(&mut guest).len(), STREAM_WINDOW as usize);
    guest.credit(op, STREAM_WINDOW, 0);
    deliver(&mut guest, &mut host);
    events(&mut host);
    numbers.credited(&mut host);
    deliver(&mut host, &mut guest);
    assert_eq!(
        events(&mut guest),
        [
            Incoming::Yielded {
                op,
                item: encode(&STREAM_WINDOW)
            },
            Incoming::Yielded {
                op,
                item: encode(&(STREAM_WINDOW + 1))
            },
        ],
        "what was held back goes, in order, once there is room"
    );
}
