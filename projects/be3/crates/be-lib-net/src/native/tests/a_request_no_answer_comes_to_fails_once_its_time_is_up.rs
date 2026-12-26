use super::*;

/// A request whose server takes it and never answers fails once its time is up
/// (`net::FETCH_TIMEOUT`, shorter here), rather than waiting forever.
#[test]
fn a_request_no_answer_comes_to_fails_once_its_time_is_up() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port on this machine");
    let port = listener.local_addr().expect("its address").port();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("the request's connection");
        // Held open, never answered, until the test ends.
        std::thread::park();
        drop(stream);
    });
    let (done, answered) = mpsc::channel();
    let native = Native {
        timeout: Duration::from_millis(200),
        ..Native::default()
    };
    let _fetching = native.fetch(
        request(port, 1024),
        Box::new(move |answer| {
            let _ = done.send(answer);
        }),
    );
    let answer = answered
        .recv_timeout(WAIT)
        .expect("the request is answered");
    assert!(
        matches!(&answer, Err(Failure::Failed(why)) if why.contains("no answer")),
        "it failed as no answer came: {answer:?}"
    );
}
