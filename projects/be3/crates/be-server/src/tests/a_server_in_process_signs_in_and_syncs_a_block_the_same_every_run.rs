use std::{
    pin::Pin,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll},
};

use tokio::io::{AsyncRead, AsyncWrite, DuplexStream, ReadBuf};

use super::*;

/// The server on the test's own thread, polled by be-sim's rounds, over streams in memory: a
/// device signs in, makes a block and publishes it, and another reads it back. Two runs send the
/// devices the same bytes (projects/be3/guides/test_host.md, The server inside).
#[test]
fn a_server_in_process_signs_in_and_syncs_a_block_the_same_every_run() {
    let first = run();
    let second = run();
    assert!(!first.is_empty(), "the devices were sent something");
    assert!(
        first == second,
        "two runs sent the devices different bytes: {} and {} bytes, first differing at {:?}",
        first.len(),
        second.len(),
        first
            .iter()
            .zip(&second)
            .position(|(one, other)| one != other)
    );
}

const STARTS_AT: i64 = 1_750_000_000_000;

/// One run, from an empty directory: the bytes each device's connection was sent, past its
/// websocket's handshake, one device's after the other's.
fn run() -> Vec<u8> {
    be_lib_build_id::install(BUILD);
    let rounds = be_sim::Rounds::new(be_sim::Run::OneAtATime);
    rounds.poll(be_sim::Polled::new());
    let directory = std::env::temp_dir().join(format!("be-server-in-process-{}", Uuid::new_v4()));
    // The server's, and the test's handle beside it on the same clock.
    let outside = crate::outside::Outside::seeded(1, STARTS_AT);
    let store = ServerStore::open_with(
        &directory,
        crate::store::StorageLimits::DEFAULT,
        None,
        outside.with_seed(2),
    )
    .unwrap();
    let (profile, token) = rounds
        .polled()
        .run(store.register("one@example.com", "One"))
        .expect("registering needs nothing but the store")
        .unwrap();
    let account = profile.account;
    drop(store);

    let (dialer, listener) = crate::listen::memory("http://be-server.test/");
    let (stop, stopped) = oneshot::channel::<()>();
    let server = rounds.polled().spawn(crate::serve_with_mail(
        listener,
        directory.clone(),
        ServerConfig {
            outside,
            ..ServerConfig::OPEN
        },
        Arc::new(crate::mail::LogDelivery),
        stopped,
    ));

    let (mut writer, written) = device(&rounds, &dialer, &token);
    let identity = test_secret(account).identity();
    let set = rounds
        .polled()
        .run(writer.call(|peer| {
            peer.write::<()>(Op::SetRecoveryKey {
                public: identity.public.0,
                signing: identity.signing.0,
                sealed: Vec::new(),
                unopened: Vec::new(),
                changes: Vec::new(),
                retirements: Vec::new(),
            })
        }))
        .expect("the server answers");
    assert!(set.is_ok(), "{set:?}");

    let organization = Uuid::from_u128(1);
    let root = be_block_keys::Entry::root(
        &test_secret(account),
        account.into_bytes(),
        be_block_keys::LogId::Organization(organization.into_bytes()),
    )
    .encode();
    let made = rounds
        .polled()
        .run(writer.call(|peer| {
            peer.write::<be_block_protocol::Organization>(Op::CreateOrganization {
                id: organization,
                name: "notes".into(),
                root,
                pinned: Vec::new(),
            })
        }))
        .expect("the server answers");
    assert!(made.is_ok(), "{made:?}");
    rounds
        .polled()
        .run(writer.open(organization))
        .expect("the server answers");

    let (block, key) = (Uuid::from_u128(2), Uuid::from_u128(3));
    let keys = KeySet {
        keys: vec![row(key, block, KeyKind::Data)],
        wrapped: Vec::new(),
    };
    rounds
        .polled()
        .run(writer.create_keyed(block, BlockParent::Root, key, keys))
        .expect("the server answers");
    let author = Author::new(account);
    let (commit, chunks) = author.compose(b"made in process\n", STARTS_AT, None);
    let objects = author
        .objects_of(commit, &chunks)
        .into_iter()
        .map(|hash| author.store.get(hash).unwrap().unwrap())
        .collect();
    let published = rounds
        .polled()
        .run(writer.call(|peer| {
            peer.write::<be_block_protocol::PublishOutcome>(Op::Publish {
                block,
                expected: None,
                commit: Some(be_block_protocol::NewCommit {
                    id: commit,
                    parents: Vec::new(),
                    held: objects_change(&[], chunks.clone()),
                    whole: false,
                    time: STARTS_AT,
                    pinned: false,
                    objects,
                    log_through: None,
                }),
                references: listing(&[], Vec::new()),
                metadata: Vec::new(),
                journal: None,
            })
        }))
        .expect("the server answers");
    assert!(
        matches!(
            published,
            Ok(be_block_protocol::PublishOutcome::Published(_))
        ),
        "{published:?}"
    );

    let (mut reader, read) = device(&rounds, &dialer, &token);
    reader.peer.organization = Some(organization);
    let contents = rounds
        .polled()
        .run(reader.call(|peer| {
            peer.read::<be_block_protocol::Contents>(Query::Blocks {
                blocks: vec![block],
                contents: true,
                held: Vec::new(),
            })
        }))
        .expect("the server answers")
        .expect("the block reads");
    assert_eq!(contents.blocks.len(), 1);
    assert_eq!(contents.blocks[0].head, Some(commit));
    let served: std::collections::HashSet<Hash> = contents
        .objects
        .iter()
        .map(|bytes| Hash::of(bytes))
        .collect();
    for hash in author.objects_of(commit, &chunks) {
        assert!(served.contains(&hash), "the reader is sent every object");
    }
    assert_eq!(rounds.round(), Ok(0), "no guest steps beside the server");
    assert_eq!(
        rounds.polled().threads_started(),
        0,
        "the server and its devices ran on the test's thread alone"
    );

    drop((writer, reader));
    let _ = stop.send(());
    rounds
        .polled()
        .run(server)
        .expect("the server stops once asked")
        .expect("the server's task ends")
        .expect("the server stops cleanly");
    let _ = std::fs::remove_dir_all(&directory);
    let mut sent = written.lock().unwrap().clone();
    sent.extend_from_slice(&read.lock().unwrap());
    sent
}

/// A device signed in with `token` over a new stream in memory, and what it is sent from then on.
fn device(
    rounds: &be_sim::Rounds,
    dialer: &crate::listen::Dialer,
    token: &str,
) -> (TestClient, Arc<Mutex<Vec<u8>>>) {
    let recorder = Recorder {
        stream: dialer.connect().expect("the server listens"),
        sent: Arc::default(),
        recording: Arc::default(),
    };
    let (sent, recording) = (Arc::clone(&recorder.sent), Arc::clone(&recorder.recording));
    let mut request = "ws://be-server.test/".into_client_request().unwrap();
    // Its own key, which the server's answer to the handshake hashes, rather than a random one.
    request.headers_mut().insert(
        "sec-websocket-key",
        "dGhlIHNhbXBsZSBub25jZQ==".parse().unwrap(),
    );
    let socket = rounds
        .polled()
        .run(async {
            let (socket, _) = client_async(request, Box::new(recorder) as Box<dyn Io>)
                .await
                .unwrap();
            // The handshake's answer carries the system's date; what follows is the server's.
            recording.store(true, Ordering::SeqCst);
            greet_over(socket, BUILD, Some(token)).await
        })
        .expect("the server answers the handshake");
    let client = rounds
        .polled()
        .run(TestClient::welcomed(socket))
        .expect("the server greets")
        .expect("the token signs in");
    (client, sent)
}

/// A stream that keeps what it reads while `recording`.
struct Recorder {
    stream: DuplexStream,
    sent: Arc<Mutex<Vec<u8>>>,
    recording: Arc<AtomicBool>,
}

impl AsyncRead for Recorder {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let before = buffer.filled().len();
        let polled = Pin::new(&mut self.stream).poll_read(context, buffer);
        if self.recording.load(Ordering::SeqCst) {
            self.sent
                .lock()
                .unwrap()
                .extend_from_slice(&buffer.filled()[before..]);
        }
        polled
    }
}

impl AsyncWrite for Recorder {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(context, bytes)
    }

    fn poll_flush(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(context)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(context)
    }
}
