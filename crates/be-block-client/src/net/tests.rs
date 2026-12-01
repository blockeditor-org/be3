use std::{
    io::{Read, Write},
    sync::mpsc,
    time::Duration,
};

use super::*;

mod a_granted_instance_reaches_secure_urls_anywhere_and_plain_ones_only_on_this_machine;
mod a_request_answers_its_status_headers_and_body_up_to_its_limit;
mod a_request_that_would_write_a_request_or_header_of_its_own_is_refused;
mod a_socket_sends_its_headers_and_hears_what_the_server_answers;

const WAIT: Duration = Duration::from_secs(30);

/// An HTTP server on this machine that answers one request with `status`, an `x-answer` header,
/// and the value of the request's `be3-test` header as the body.
fn answer_once(status: u16) -> u16 {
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
        let sent = head
            .lines()
            .find_map(|line| line.strip_prefix("be3-test: "))
            .unwrap_or_default()
            .trim()
            .to_owned();
        let answer = format!(
            "HTTP/1.1 {status} Whatever\r\nContent-Length: {}\r\nX-Answer: yes\r\nConnection: close\r\n\r\n{sent}",
            sent.len()
        );
        let _ = stream.write_all(answer.as_bytes());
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
    Native.fetch(
        request,
        Box::new(move |answer| {
            let _ = done.send(answer);
        }),
    );
    answered.recv_timeout(WAIT).expect("the request is answered")
}
