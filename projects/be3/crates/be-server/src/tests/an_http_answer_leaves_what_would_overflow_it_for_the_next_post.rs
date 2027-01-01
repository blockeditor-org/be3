use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;

/// Posts `frames` and returns the frames answered and whether the server said it has more.
async fn post(
    stream: &mut tokio::net::TcpStream,
    session: &str,
    frames: &[Vec<u8>],
) -> (Vec<Vec<u8>>, bool) {
    let mut body = Vec::new();
    for frame in frames {
        body.extend_from_slice(&(frame.len() as u32).to_be_bytes());
        body.extend_from_slice(frame);
    }
    stream
        .write_all(
            format!(
                "POST /api/be/http HTTP/1.1\r\nHost: test\r\nBe3-Session: {session}\r\nContent-Length: {}\r\n\r\n",
                body.len()
            )
            .as_bytes(),
        )
        .await
        .unwrap();
    stream.write_all(&body).await.unwrap();
    let mut received = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    let end = loop {
        if let Some(end) = received.windows(4).position(|window| window == b"\r\n\r\n") {
            break end + 4;
        }
        let read = stream.read(&mut chunk).await.unwrap();
        assert!(read > 0, "the server closed the connection");
        received.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&received[..end]).to_ascii_lowercase();
    assert!(head.starts_with("http/1.1 200"), "{head}");
    let length: usize = head
        .lines()
        .find_map(|line| line.strip_prefix("content-length:"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let more = head.lines().any(|line| line.starts_with("be3-more:"));
    let mut body = received[end..].to_vec();
    while body.len() < length {
        let read = stream.read(&mut chunk).await.unwrap();
        assert!(read > 0, "the server closed the connection");
        body.extend_from_slice(&chunk[..read]);
    }
    let mut frames = Vec::new();
    let mut rest = &body[..];
    while rest.len() >= 4 {
        let size = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
        frames.push(rest[4..4 + size].to_vec());
        rest = &rest[4 + size..];
    }
    (frames, more)
}

fn answered(frames: &[Vec<u8>]) -> usize {
    frames
        .iter()
        .filter(|frame| {
            matches!(
                be_wasm_ops::FrameHead::of(frame),
                Ok(be_wasm_ops::FrameHead::Complete { .. })
            )
        })
        .count()
}

#[tokio::test]
async fn an_http_answer_leaves_what_would_overflow_it_for_the_next_post() {
    let harness = Harness::start().await;
    let mut owner = harness.member("large@example.com").await;
    let account = owner.id();
    let organization = owner.organization("large").await;
    let author = Author::new(account);
    let block = owner.create_block(BlockParent::Root).await;
    let (commit, mut chunks) = author.compose(b"large objects\n", 1_000, None);
    let large: Vec<Hash> = (0..4u8)
        .map(|fill| author.store.put(&vec![fill; 3 << 20]).unwrap())
        .collect();
    owner
        .upload(&author.store, &author.objects_of(commit, &chunks))
        .await;
    // One at a time: together they would not fit in one frame.
    for hash in &large {
        owner.upload(&author.store, &[*hash]).await;
    }
    chunks.extend_from_slice(&large);
    let response = owner
        .call(|peer| {
            peer.write::<be_block_protocol::PublishOutcome>(be_block_protocol::Op::Publish {
                block,
                expected: None,
                commit: Some(be_block_protocol::NewCommit {
                    id: commit,
                    parents: Vec::new(),
                    held: objects_change(&[], chunks),
                    whole: false,
                    time: 1_000,
                    pinned: false,
                    objects: Vec::new(),
                    log_through: None,
                }),
                references: listing(&[], Vec::new()),
                metadata: Vec::new(),
                journal: None,
            })
        })
        .await;
    assert!(response.is_ok(), "{response:?}");

    let mut stream = tokio::net::TcpStream::connect(harness.address)
        .await
        .unwrap();
    let (_, session, _) = a_client_speaks_the_protocol_over_http_posts::post(
        &mut stream,
        None,
        &[&token_hello(&owner.token)],
    )
    .await;
    let session = session.unwrap();
    let mut posted = a_client_speaks_the_protocol_over_http_posts::Posted::new();

    // Each read answers the head's objects that fit in half a frame, a large one among them.
    let mut reads: Vec<_> = large
        .iter()
        .map(|_| {
            server::client::read(
                &posted.peer,
                Some(organization),
                Query::Blocks {
                    blocks: vec![block],
                    contents: true,
                    held: Vec::new(),
                },
                false,
            )
        })
        .collect();
    let sent = posted.frames();
    let (mut frames, more) = post(&mut stream, &session, &sent).await;
    assert!(
        answered(&frames) < large.len() && more,
        "one post's answers stop once they fill a reply, and say there is more"
    );
    let mut posts = 1;
    let mut more = more;
    while more {
        let (next, further) = post(&mut stream, &session, &[]).await;
        frames.extend(next);
        more = further;
        posts += 1;
        assert!(posts <= large.len(), "every post answers something");
    }
    assert_eq!(answered(&frames), large.len());
    posted.heard(&frames);
    for read in &mut reads {
        let std::task::Poll::Ready(Ok(Ok(be_block_protocol::Page::Contents(contents)))) =
            poll(read)
        else {
            panic!("a read was not answered");
        };
        assert!(
            contents.objects.contains(&vec![0; 3 << 20]),
            "a read was not answered with the large object"
        );
    }
    harness.stop().await;
}
