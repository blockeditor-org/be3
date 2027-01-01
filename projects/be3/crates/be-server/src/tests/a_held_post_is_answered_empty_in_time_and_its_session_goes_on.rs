use super::a_client_speaks_the_protocol_over_http_posts::*;
use super::*;

#[tokio::test]
async fn a_held_post_is_answered_empty_in_time_and_its_session_goes_on() {
    let harness = Harness::start().await;
    let owner = harness.member("held@example.com").await;
    let (mut posted, mut stream, session) = Posted::open(&harness, &owner.token).await;
    tokio::time::pause();
    for _ in 0..4 {
        let started = tokio::time::Instant::now();
        let (status, _, frames) = post(&mut stream, Some(&session), &[]).await;
        assert_eq!((status, frames.len()), (200, 0));
        assert!(started.elapsed() >= crate::http::HOLD);
    }
    tokio::time::resume();
    let mut read = server::client::read(&posted.peer, None, Query::Organizations, false);
    let (_, _, frames) = post(&mut stream, Some(&session), &refs(&posted.frames())).await;
    posted.heard(&frames);
    assert!(matches!(poll(&mut read), std::task::Poll::Ready(Ok(Ok(_)))));
    harness.stop().await;
}
