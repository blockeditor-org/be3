use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;

/// The start of a WebSocket upgrade, which the server answers with `HTTP/1.1 101`.
const UPGRADE: &[u8] = b"GET / HTTP/1.1\r\nHost: be-server.test\r\nUpgrade: websocket\r\n\
    Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
    Sec-WebSocket-Version: 13\r\n\r\n";

/// A connection to a server in memory that `stall` stopped, or that `hold_new` held as it was
/// made, stays open and carries nothing: asked for an upgrade, it never answers, and the runtime
/// goes idle waiting. A `cut` ends both, and once nothing is held a new one is answered again.
#[test]
fn a_stalled_or_held_connection_in_memory_carries_nothing_until_it_is_cut() {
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
    let asks = |mut stream: tokio::io::DuplexStream| {
        rounds.polled().run(async move {
            stream.write_all(UPGRADE).await.unwrap();
            let mut answer = vec![0; 12];
            stream.read_exact(&mut answer).await.map(|_| answer)
        })
    };

    let stalled = server.connect().expect("the server listens");
    server.stall();
    assert!(
        asks(stalled).is_none(),
        "a stalled connection answers nothing"
    );

    server.hold_new(true);
    let held = server.connect().expect("a held connection is accepted");
    let mut ended = server.connect().expect("so is another");
    assert!(asks(held).is_none(), "a held connection answers nothing");
    server.cut();
    rounds
        .polled()
        .run(async move {
            let mut rest = Vec::new();
            ended.read_to_end(&mut rest).await
        })
        .expect("a cut ends a held connection rather than leaving it waiting")
        .expect("it ends cleanly");
    server.hold_new(false);
    let answer = asks(server.connect().expect("the server listens"))
        .expect("a connection made once nothing is held is answered")
        .expect("it reads the answer");
    assert_eq!(answer, b"HTTP/1.1 101");
}
