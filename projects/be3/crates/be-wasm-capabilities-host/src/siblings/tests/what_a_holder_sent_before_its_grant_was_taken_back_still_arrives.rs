use super::*;

/// Whether it is on its way as the one that serves it hears of that, as it may be on the web, or
/// there already: `next` hands it over, and only then says that the grant was taken back.
#[test]
fn what_a_holder_sent_before_its_grant_was_taken_back_still_arrives() {
    let taken_back = || Err(TAKEN_BACK.to_owned());
    let (holder, end, piped) = pipe(&(Arc::new(|| {}) as be_wasm_guest_host::Wake)).unwrap();
    let holder = Arc::new(holder);
    let mut server = Server::new(end);
    sends(&holder, b"the last");
    server.change(Change::TakenBack {
        sent: piped.crossed(1).0,
    });
    server.step();
    assert_eq!(
        server.heard(),
        [Ok(vec![b"the last".to_vec()]), taken_back()]
    );

    let (holder, end, _piped) = pipe(&(Arc::new(|| {}) as be_wasm_guest_host::Wake)).unwrap();
    let holder = Arc::new(holder);
    let mut server = Server::new(end);
    sends(&holder, b"the first");
    server.change(Change::TakenBack { sent: 2 });
    server.step();
    assert_eq!(server.heard(), [Ok(vec![b"the first".to_vec()])]);
    sends(&holder, b"the last");
    server.step();
    assert_eq!(
        server.heard(),
        [Ok(vec![b"the last".to_vec()]), taken_back()]
    );
}
