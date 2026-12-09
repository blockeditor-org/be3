use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;

/// A test's server in memory runs on the runtime its rounds poll: it makes accounts and signs
/// devices in through the test's store, the same ids every run, and answers a connection dialed
/// to it, with no thread but the test's.
#[test]
fn a_server_in_memory_makes_accounts_and_answers_a_dialed_connection_on_the_tests_thread() {
    let accounts: Vec<Uuid> = (0..2)
        .map(|_| {
            let rounds = be_sim::Rounds::new(be_sim::Run::OneAtATime);
            rounds.poll(be_sim::Polled::new());
            let server = Server::with(Options {
                starts_at: Some(1_750_000_000_000),
                transport: Transport::Memory {
                    runtime: rounds.polled().handle().clone(),
                    seed: 7,
                },
                ..Options::default()
            });
            let account = server.account("One");
            assert!(!server.token(account.id).is_empty());
            let mut stream = server.connect().expect("the server listens");
            let answer = rounds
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
                    let mut answer = vec![0; 12];
                    stream.read_exact(&mut answer).await.unwrap();
                    answer
                })
                .expect("the server answers");
            assert_eq!(answer, b"HTTP/1.1 101");
            server.offline(true);
            assert!(server.connect().is_none(), "offline, no connection reaches it");
            server.offline(false);
            assert!(server.connect().is_some(), "back, one does again");
            assert_eq!(rounds.polled().threads_started(), 0);
            account.id
        })
        .collect();
    assert_eq!(
        accounts[0], accounts[1],
        "a seeded server makes the same ids"
    );
}
