use super::*;

/// A request to a server that never answers, dropped while it waits, is cancelled: its
/// connection closes, which the server sees, and it answers nothing.
#[test]
fn a_dropped_request_closes_its_connection() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port on this machine");
    let port = listener.local_addr().expect("its address").port();
    let (heard, asked) = mpsc::channel();
    let (closed, gone) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("the request's connection");
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if stream.read(&mut byte).unwrap_or(0) == 0 {
                return;
            }
            head.push(byte[0]);
        }
        let _ = heard.send(());
        // Never answers: reads until the client lets go of the connection.
        while stream.read(&mut byte).is_ok_and(|read| read > 0) {}
        let _ = closed.send(());
    });
    let (done, answered) = mpsc::channel();
    let fetching = Native::default().fetch(
        request(port, 1024),
        Box::new(move |answer| {
            let _ = done.send(answer);
        }),
    );
    asked
        .recv_timeout(WAIT)
        .expect("the server heard the request");
    drop(fetching);
    gone.recv_timeout(WAIT)
        .expect("the server saw the connection close");
    assert!(
        answered.try_recv().is_err(),
        "a cancelled request answers nothing"
    );
}
