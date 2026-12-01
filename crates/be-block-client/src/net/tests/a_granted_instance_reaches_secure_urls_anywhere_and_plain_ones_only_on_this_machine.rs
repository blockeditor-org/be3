use super::*;

#[test]
fn a_granted_instance_reaches_secure_urls_anywhere_and_plain_ones_only_on_this_machine() {
    assert_eq!(socket_reachable("wss://example.com/api/be"), Ok(()));
    assert_eq!(socket_reachable("ws://127.0.0.1:8080/api/be"), Ok(()));
    assert_eq!(socket_reachable("ws://localhost/api/be"), Ok(()));
    assert_eq!(request_reachable("http://[::1]:80/x"), Ok(()));
    assert_eq!(request_reachable("https://example.com/x"), Ok(()));
    assert!(socket_reachable("ws://example.com/api/be").is_err());
    assert!(request_reachable("http://example.com").is_err());
    assert!(socket_reachable("ws://localhost.example.com/").is_err());
    assert!(
        socket_reachable("ws://localhost@example.com/").is_err(),
        "the host checked is the one connected to, not what a URL's user name says"
    );
    assert!(request_reachable("http://localhost@example.com/").is_err());
    assert!(request_reachable("ftp://localhost/").is_err());
    assert!(request_reachable("localhost").is_err());

    let (events, heard) = mpsc::channel();
    let _socket = Native.connect(
        "ws://example.com/api/be".to_owned(),
        Vec::new(),
        Box::new(move |event| {
            let _ = events.send(event);
        }),
    );
    assert!(
        matches!(heard.recv_timeout(WAIT), Ok(SocketEvent::Opened(Err(_)))),
        "a plain socket to another machine does not open"
    );
}
