use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;

/// The number of the next post: one counter does for every session, as only the order matters.
pub(super) fn next_post() -> u64 {
    static POSTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    POSTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

pub(super) async fn post(
    stream: &mut tokio::net::TcpStream,
    session: Option<&str>,
    frames: &[&[u8]],
) -> (u16, Option<String>, Vec<Vec<u8>>) {
    post_authorized(stream, session, frames, None).await
}

pub(super) async fn post_authorized(
    stream: &mut tokio::net::TcpStream,
    session: Option<&str>,
    frames: &[&[u8]],
    authorization: Option<&str>,
) -> (u16, Option<String>, Vec<Vec<u8>>) {
    send(stream, session, next_post(), frames, authorization).await;
    answer(stream).await
}

/// Sends the post `number` of `session`, whose answer `answer` reads.
pub(super) async fn send(
    stream: &mut tokio::net::TcpStream,
    session: Option<&str>,
    number: u64,
    frames: &[&[u8]],
    authorization: Option<&str>,
) {
    let mut body = Vec::new();
    for frame in frames {
        body.extend_from_slice(&(frame.len() as u32).to_be_bytes());
        body.extend_from_slice(frame);
    }
    let mut head = format!(
        "POST /api/be/http HTTP/1.1\r\nHost: test\r\nContent-Length: {}\r\n",
        body.len()
    );
    if let Some(session) = session {
        head.push_str(&format!("Be3-Session: {session}\r\nBe3-Post: {number}\r\n"));
    }
    if let Some(authorization) = authorization {
        head.push_str(&format!("Authorization: {authorization}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).await.unwrap();
    stream.write_all(&body).await.unwrap();
}

/// Sends the empty post `number` of `session`, and returns once the server holds it.
pub(super) async fn hold(stream: &mut tokio::net::TcpStream, session: &str, number: u64) {
    let (place, key) = (crate::http::HELD_PAUSE, number.into());
    be_lib_test_pause::hold(place, key);
    send(stream, Some(session), number, &[], None).await;
    be_lib_test_pause::reached(place, key, 1).await;
    be_lib_test_pause::release(place, key);
}

pub(super) async fn answer(
    stream: &mut tokio::net::TcpStream,
) -> (u16, Option<String>, Vec<Vec<u8>>) {
    let mut received = Vec::new();
    let mut chunk = [0u8; 4096];
    let end = loop {
        if let Some(end) = received.windows(4).position(|window| window == b"\r\n\r\n") {
            break end + 4;
        }
        let read = stream.read(&mut chunk).await.unwrap();
        assert!(read > 0, "the server closed the connection");
        received.extend_from_slice(&chunk[..read]);
    };
    let text = String::from_utf8_lossy(&received[..end]).to_string();
    let status = text.split_whitespace().nth(1).unwrap().parse().unwrap();
    let header = |name: &str| {
        text.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name)
                .then(|| value.trim().to_owned())
        })
    };
    let length: usize = header("content-length").unwrap().parse().unwrap();
    let mut body = received[end..].to_vec();
    while body.len() < length {
        let read = stream.read(&mut chunk).await.unwrap();
        assert!(read > 0, "the server closed the connection");
        body.extend_from_slice(&chunk[..read]);
    }
    let mut frames = Vec::new();
    let mut rest = &body[..];
    while status == 200 && rest.len() >= 4 {
        let size = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
        frames.push(rest[4..4 + size].to_vec());
        rest = &rest[4 + size..];
    }
    (status, header("be3-session"), frames)
}

pub(super) struct Posted {
    pub(super) peer: At,
    outbound: tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>,
}

impl Posted {
    /// A session of `token`'s account, and the connection that opened it.
    pub(super) async fn open(
        harness: &Harness,
        token: &str,
    ) -> (Self, tokio::net::TcpStream, String) {
        let mut stream = tokio::net::TcpStream::connect(harness.address)
            .await
            .unwrap();
        let (_, session, _) = post(&mut stream, None, &[&token_hello(token)]).await;
        (Self::new(), stream, session.unwrap())
    }

    pub(super) fn new() -> Self {
        let (sending, outbound) = tokio::sync::mpsc::unbounded_channel();
        let peer = Peer::new(be_wasm_ops::Side::Guest, move |frame| {
            let _ = sending.send(frame);
        });
        Self {
            peer: At {
                peer,
                organization: None,
            },
            outbound,
        }
    }

    pub(super) fn frames(&mut self) -> Vec<Vec<u8>> {
        std::iter::from_fn(|| self.outbound.try_recv().ok()).collect()
    }

    pub(super) fn heard(&self, frames: &[Vec<u8>]) {
        for frame in frames {
            self.peer.peer.receive(frame).unwrap();
        }
    }
}

pub(super) fn refs(frames: &[Vec<u8>]) -> Vec<&[u8]> {
    frames.iter().map(Vec::as_slice).collect()
}

#[tokio::test]
async fn a_client_speaks_the_protocol_over_http_posts() {
    let harness = Harness::start().await;
    let mut stream = tokio::net::TcpStream::connect(harness.address)
        .await
        .unwrap();

    let mut anonymous = tokio::net::TcpStream::connect(harness.address)
        .await
        .unwrap();
    let (status, session, frames) = post(&mut anonymous, None, &[&one_shot_hello()]).await;
    assert_eq!(status, 200);
    let refused = welcome_of(&frames[0]);
    assert!(
        matches!(&refused, Err(Error { code, .. }) if *code == ErrorCode::NotAuthenticated),
        "{refused:?}"
    );
    assert_eq!(
        session, None,
        "a greeting that signs nothing in opened a session"
    );

    let (_, token) = ServerStore::open(&harness.directory)
        .unwrap()
        .register("http@example.com", "Http")
        .await
        .unwrap();
    let (status, session, frames) = post(&mut stream, None, &[&token_hello(&token)]).await;
    assert_eq!(status, 200);
    let welcome = welcome_of(&frames[0]);
    assert!(matches!(welcome, Ok(Authenticated { .. })), "{welcome:?}");
    let session = session.expect("a greeting that signs in opens a session");
    let mut posted = Posted::new();

    let mut list = server::client::read(&posted.peer, None, Query::Organizations, false);
    let mut again = server::client::read(&posted.peer, None, Query::Organizations, false);
    let sent = posted.frames();
    let (_, _, frames) = post(&mut stream, Some(&session), &refs(&sent)).await;
    let answered: Vec<be_wasm_ops::OpId> = frames
        .iter()
        .filter_map(|frame| match be_wasm_ops::FrameHead::of(frame) {
            Ok(be_wasm_ops::FrameHead::Complete { op, .. }) => Some(op),
            _ => None,
        })
        .collect();
    assert_eq!(
        answered,
        [list.op(), again.op()],
        "two frames in one post were not both answered, in order"
    );
    posted.heard(&frames);
    assert!(
        matches!(poll(&mut list), std::task::Poll::Ready(Ok(Ok(_))))
            && matches!(poll(&mut again), std::task::Poll::Ready(Ok(Ok(_)))),
        "two frames in one post were not both answered signed in"
    );

    let listing = Posted::new();
    let _listed = listing
        .peer
        .read::<Vec<be_block_protocol::Organization>>(be_block_protocol::Query::Organizations);
    let mut listing = listing;
    let list = listing.frames();
    let (status, _, _) = post(&mut stream, Some("not-a-session"), &refs(&list)).await;
    assert_eq!(status, 404);

    let mut stranger = tokio::net::TcpStream::connect(harness.address)
        .await
        .unwrap();
    let (status, session, frames) = post(
        &mut stranger,
        None,
        &[&hello(
            "another build",
            &be_block_protocol::Greeting::default(),
        )],
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(build_of(&frames[0]).as_deref(), Some(BUILD));
    assert_eq!(session, None, "another build was given a session");

    let authorization = format!("Bearer {token}");
    let mut proxy = tokio::net::TcpStream::connect(harness.address)
        .await
        .unwrap();
    let (_, session, frames) =
        post_authorized(&mut proxy, None, &[&one_shot_hello()], Some(&authorization)).await;
    assert!(
        matches!(welcome_of(&frames[0]), Ok(Authenticated { token: be_block_protocol::Secret(token), .. }) if token.is_empty()),
        "the injected header did not sign the greeting in, or its token was told back"
    );
    let session = session.unwrap();
    let mut proxied = Posted::new();
    let _listed = proxied
        .peer
        .read::<Vec<be_block_protocol::Organization>>(be_block_protocol::Query::Organizations);
    let list = proxied.frames();
    let (status, _, _) = post_authorized(
        &mut proxy,
        Some(&session),
        &refs(&list),
        Some(&authorization),
    )
    .await;
    assert_eq!(status, 200);
    let (status, _, _) = post(&mut proxy, Some(&session), &refs(&list)).await;
    assert_eq!(
        status, 401,
        "a session id alone must not replace the injected account token"
    );
    harness.stop().await;
}
