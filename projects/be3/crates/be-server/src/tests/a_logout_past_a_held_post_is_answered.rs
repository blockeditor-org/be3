use super::a_client_speaks_the_protocol_over_http_posts::*;
use super::*;

/// The post that logs out ends the session, and the one before it, held or still on its way, is
/// answered with nothing rather than refused: the client reads its answer first.
#[tokio::test]
async fn a_logout_past_a_held_post_is_answered() {
    let harness = Harness::start().await;
    for held_first in [true, false] {
        let email = format!("held-{held_first}@example.com");
        let token = harness.register(&email, "Held").await;
        let (mut posted, mut stream, session) = Posted::open(&harness, &token).await;
        let mut holding = tokio::net::TcpStream::connect(harness.address)
            .await
            .unwrap();
        let (held, next) = (next_post(), next_post());
        if held_first {
            hold(&mut holding, &session, held).await;
        }
        let mut logout = server::client::write(&posted.peer, None, vec![Op::RevokeToken(None)]);
        send(
            &mut stream,
            Some(&session),
            next,
            &refs(&posted.frames()),
            None,
        )
        .await;
        let (status, _, frames) = answer(&mut stream).await;
        assert_eq!(status, 200);
        posted.heard(&frames);
        assert!(matches!(
            poll(&mut logout),
            std::task::Poll::Ready(Ok(Ok(_)))
        ));
        if !held_first {
            send(&mut holding, Some(&session), held, &[], None).await;
        }
        let (status, _, frames) = answer(&mut holding).await;
        assert_eq!((status, frames.len()), (200, 0), "held first: {held_first}");
    }
    harness.stop().await;
}
