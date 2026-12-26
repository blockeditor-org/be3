use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;

/// A connection to a server in memory, opened before it goes offline, reads the end of its
/// stream afterwards, even when the server came back before the connection was polled again;
/// while it is away no new one reaches it, and once back one does.
#[test]
fn going_offline_in_memory_cuts_the_connections_made_before_even_when_it_comes_back_at_once() {
    let rounds = be_sim::Rounds::new(be_sim::Run::OneAtATime);
    rounds.poll(be_sim::Polled::new());
    let ticks = rounds.polled().ticks();
    let server = Server::with(Options {
        starts_at: Some(1_750_000_000_000),
        transport: Transport::Memory {
            runtime: rounds.polled().handle().clone(),
            polling: rounds.polling(),
            seed: 7,
            ticks,
        },
        ..Options::default()
    });
    let mut stream = server.connect().expect("the server listens");
    let mut answer = vec![0; 12];
    let (mut stream, answer) = rounds
        .polled()
        .run(async move {
            stream
                .write_all(
                    b"GET / HTTP/1.1\r\nHost: be-server.test\r\nUpgrade: websocket\r\n\
                      Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
                      Sec-WebSocket-Version: 13\r\n\r\n",
                )
                .await
                .unwrap();
            stream.read_exact(&mut answer).await.unwrap();
            (stream, answer)
        })
        .expect("the server answers");
    assert_eq!(answer, b"HTTP/1.1 101");

    server.offline(true);
    assert!(
        server.connect().is_none(),
        "offline, no connection reaches it"
    );
    server.offline(false);
    // What is left of the server's answer, then the end of the stream: a connection that was
    // not cut would wait for more, and `run` would find the runtime idle first.
    rounds
        .polled()
        .run(async move {
            let mut rest = Vec::new();
            stream.read_to_end(&mut rest).await
        })
        .expect("the cut connection ends rather than waits")
        .expect("it ends cleanly");
    assert!(
        server.connect().is_some(),
        "back, a new connection reaches it"
    );
}
