use super::a_client_speaks_the_protocol_over_http_posts::*;
use super::*;

/// It takes none of what the later one is answered, whichever of the two reaches the server first.
#[tokio::test]
async fn a_held_post_gives_way_to_one_with_frames() {
    let harness = Harness::start().await;
    let owner = harness.member("held@example.com").await;
    let (mut posted, mut stream, session) = Posted::open(&harness, &owner.token).await;
    let mut holding = tokio::net::TcpStream::connect(harness.address)
        .await
        .unwrap();
    for held_first in [true, false] {
        let (held, next) = (next_post(), next_post());
        if held_first {
            send(&mut holding, Some(&session), held, &[], None).await;
        }
        let mut read = server::client::read(&posted.peer, None, Query::Organizations, false);
        send(
            &mut stream,
            Some(&session),
            next,
            &refs(&posted.frames()),
            None,
        )
        .await;
        let (_, _, answered) = answer(&mut stream).await;
        if !held_first {
            // The next has been answered by then, so this one can only be the later to come.
            send(&mut holding, Some(&session), held, &[], None).await;
        }
        let (status, _, frames) = answer(&mut holding).await;
        assert_eq!((status, frames.len()), (200, 0));
        posted.heard(&answered);
        assert!(matches!(poll(&mut read), std::task::Poll::Ready(Ok(Ok(_)))));
    }
    harness.stop().await;
}
