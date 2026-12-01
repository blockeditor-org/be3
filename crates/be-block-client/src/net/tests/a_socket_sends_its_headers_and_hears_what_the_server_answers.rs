use tokio_tungstenite::tungstenite::{Message, handshake::server};

use super::*;

#[test]
fn a_socket_sends_its_headers_and_hears_what_the_server_answers() {
    let runtime = tokio::runtime::Runtime::new().expect("a runtime for the server");
    let listener = runtime
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .expect("a port on this machine");
    let port = listener.local_addr().expect("its address").port();
    runtime.spawn(async move {
        use futures_util::{SinkExt, StreamExt};
        let (stream, _) = listener.accept().await.expect("the socket's connection");
        let (header, sent) = std::sync::mpsc::channel();
        let callback = move |request: &server::Request, response: server::Response| {
            let value = request
                .headers()
                .get("be3-test")
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default()
                .to_owned();
            let _ = header.send(value);
            Ok(response)
        };
        let mut socket = tokio_tungstenite::accept_hdr_async(stream, callback)
            .await
            .expect("the handshake");
        let header = sent.recv().unwrap_or_default();
        while let Some(Ok(message)) = socket.next().await {
            if let Message::Binary(message) = message {
                let answer = [header.as_bytes(), b" ", &message].concat();
                let _ = socket.send(Message::Binary(answer)).await;
                break;
            }
        }
        let _ = socket.close(None).await;
    });

    let (events, heard) = mpsc::channel();
    let mut socket = Native.connect(
        format!("ws://127.0.0.1:{port}/api/be"),
        vec![Header {
            name: "be3-test".to_owned(),
            value: "granted".to_owned(),
        }],
        Box::new(move |event| {
            let _ = events.send(event);
        }),
    );
    let (sent, done) = mpsc::channel();
    socket.send(
        b"hello".to_vec(),
        Box::new(move |result| {
            let _ = sent.send(result);
        }),
    );
    assert_eq!(heard.recv_timeout(WAIT), Ok(SocketEvent::Opened(Ok(()))));
    assert_eq!(done.recv_timeout(WAIT), Ok(Ok(())), "a send before it opened waits for it");
    assert_eq!(
        heard.recv_timeout(WAIT),
        Ok(SocketEvent::Message(b"granted hello".to_vec())),
        "the server heard the handshake's header and the message"
    );
    assert_eq!(
        heard.recv_timeout(WAIT),
        Ok(SocketEvent::Ended(Ok(()))),
        "the server closing it ends it"
    );
}
