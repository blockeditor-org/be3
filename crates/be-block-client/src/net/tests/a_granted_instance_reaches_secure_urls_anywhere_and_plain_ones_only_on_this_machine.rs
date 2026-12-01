use super::*;

#[test]
fn a_granted_instance_reaches_secure_urls_anywhere_and_plain_ones_only_on_this_machine() {
    assert_eq!(reachable("wss://example.com/api/be", "wss", "ws"), Ok(()));
    assert_eq!(reachable("ws://127.0.0.1:8080/api/be", "wss", "ws"), Ok(()));
    assert_eq!(reachable("ws://localhost/api/be", "wss", "ws"), Ok(()));
    assert_eq!(reachable("http://[::1]:80/x", "https", "http"), Ok(()));
    assert!(reachable("ws://example.com/api/be", "wss", "ws").is_err());
    assert!(reachable("http://example.com", "https", "http").is_err());
    assert!(reachable("ws://localhost.example.com/", "wss", "ws").is_err());
    assert!(reachable("ftp://localhost/", "https", "http").is_err());
    assert!(reachable("localhost", "https", "http").is_err());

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
