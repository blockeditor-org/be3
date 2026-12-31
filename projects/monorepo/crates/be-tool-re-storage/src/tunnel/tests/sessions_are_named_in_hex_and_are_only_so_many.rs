use super::*;

#[tokio::test]
async fn sessions_are_named_in_hex_and_are_only_so_many() {
    let upstream = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = upstream.local_addr().unwrap().to_string();
    let tunnel = Tunnel::new(&address, Duration::from_secs(240));
    let open = async |session: &str| {
        let session = session.to_owned();
        let query = Query {
            session,
            offset: 0,
            ack: 0,
        };
        tunnel.open(&query).await.status()
    };
    // The second is 32 bytes long, its eighth inside a character.
    for name in ["", "0123456é0123456789abcdef0123456", &"g".repeat(32)] {
        assert_eq!(open(name).await, StatusCode::BAD_REQUEST, "{name}");
    }
    let name = |number: usize| format!("{number:032x}");
    let (live, ..) = session().await;
    let ended = async |unread: &'static [u8]| {
        let (session, ..) = session().await;
        session.end();
        session.state.lock().unwrap().down.push(unread.into());
        session
    };
    // One that ended counts while it holds what its client has not read, and not after.
    let (unread, over) = (ended(b"unread").await, ended(b"").await);
    let hold = |number: usize, session: &Arc<Session>| {
        let mut sessions = tunnel.sessions.lock().unwrap();
        sessions.insert(name(number), Arc::clone(session));
    };
    hold(1, &unread);
    hold(MOST_SESSIONS, &over);
    for number in 2..MOST_SESSIONS {
        hold(number, &live);
    }
    assert_eq!(open(&name(0)).await, StatusCode::OK);
    let more = open(&name(MOST_SESSIONS + 1)).await;
    assert_eq!(more, StatusCode::INSUFFICIENT_STORAGE);
    assert_eq!(open(&name(0)).await, StatusCode::OK);
}
