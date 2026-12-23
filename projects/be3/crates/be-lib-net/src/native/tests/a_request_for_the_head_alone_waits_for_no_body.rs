use super::*;

#[test]
fn a_request_for_the_head_alone_waits_for_no_body() {
    let port = serve_once(|_| b"HTTP/1.1 200 OK\r\nContent-Length: 9000\r\n\r\n".to_vec());
    let head = Request {
        method: "HEAD".to_owned(),
        ..request(port, 1024)
    };
    let answered = fetched(head).expect("the headers are the whole answer");
    assert_eq!((answered.status, answered.body), (200, Vec::new()));
}
