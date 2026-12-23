use std::{
    io::{Read, Write},
    sync::mpsc,
    time::Duration,
};

use super::*;

mod a_dropped_request_closes_its_connection;
mod a_request_answers_its_status_headers_and_body_up_to_its_limit;
mod a_request_asks_for_gzip_and_answers_the_body_unpacked_up_to_its_limit;
mod a_request_for_the_head_alone_waits_for_no_body;
mod a_request_no_answer_comes_to_fails_once_its_time_is_up;
mod a_socket_sends_its_headers_and_hears_what_the_server_answers;

const WAIT: Duration = Duration::from_secs(30);

/// An HTTP server on this machine that answers one request with `status`, an `x-answer` header,
/// and the value of the request's `be3-test` header as the body.
fn answer_once(status: u16) -> u16 {
    serve_once(move |head| {
        let sent = head
            .lines()
            .find_map(|line| line.strip_prefix("be3-test: "))
            .unwrap_or_default()
            .trim();
        format!(
            "HTTP/1.1 {status} Whatever\r\nContent-Length: {}\r\nX-Answer: yes\r\nConnection: close\r\n\r\n{sent}",
            sent.len()
        )
        .into_bytes()
    })
}

/// An HTTP server on this machine that answers one request with what `answer` says to its head,
/// in lower case.
fn serve_once(answer: impl FnOnce(&str) -> Vec<u8> + Send + 'static) -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port on this machine");
    let port = listener.local_addr().expect("its address").port();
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
        let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
        let _ = stream.write_all(&answer(&head));
    });
    port
}

fn request(port: u16, limit: u64) -> Request {
    Request {
        method: "GET".to_owned(),
        url: format!("http://127.0.0.1:{port}/"),
        headers: vec![Header {
            name: "be3-test".to_owned(),
            value: "granted".to_owned(),
        }],
        body: Vec::new(),
        limit,
        cookies: false,
    }
}

fn fetched(request: Request) -> Result<Response, Failure> {
    let (done, answered) = mpsc::channel();
    let _fetching = Native::default().fetch(
        request,
        Box::new(move |answer| {
            let _ = done.send(answer);
        }),
    );
    answered
        .recv_timeout(WAIT)
        .expect("the request is answered")
}
