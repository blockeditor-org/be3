use super::a_client_speaks_the_protocol_over_http_posts::{Posted, post, refs};
use super::*;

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

    let (mut posted, mut stream, session) = Posted::open(&harness, &owner.token).await;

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
    let (_, _, mut frames) = post(&mut stream, Some(&session), &refs(&sent)).await;
    assert!(
        answered(&frames) < large.len(),
        "one post's answers stop once they fill a reply"
    );
    while answered(&frames) < large.len() {
        let (_, _, next) = post(&mut stream, Some(&session), &[]).await;
        assert!(!next.is_empty(), "a post with more to answer is not held");
        frames.extend(next);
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
