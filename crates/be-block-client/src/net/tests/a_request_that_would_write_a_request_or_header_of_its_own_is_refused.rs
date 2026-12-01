use super::*;

#[test]
fn a_request_that_would_write_a_request_or_header_of_its_own_is_refused() {
    let port = answer_once(200);
    let smuggling = Request {
        method: "GET / HTTP/1.1\r\nX: y\r\n\r\nPOST".to_owned(),
        ..request(port, 1024)
    };
    assert!(
        matches!(fetched(smuggling), Err(Failure::Invalid(_))),
        "a method is a token"
    );
    for url in [
        format!("http://127.0.0.1:{port}/a b"),
        format!("http://127.0.0.1:{port}/a\r\nX-Smuggled: yes"),
        "http://127.0.0.1\r\nX: y/".to_owned(),
        "http:///nothing".to_owned(),
    ] {
        let invalid = Request {
            url: url.clone(),
            ..request(port, 1024)
        };
        assert!(
            matches!(fetched(invalid), Err(Failure::Invalid(_))),
            "{url:?} is refused before anything is sent"
        );
    }
    assert_eq!(
        fetched(request(port, 1024)).map(|answered| answered.body),
        Ok(b"granted".to_vec()),
        "the server heard nothing before the one valid request"
    );
}
