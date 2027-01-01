use super::a_client_speaks_the_protocol_over_http_posts::*;
use super::*;

#[tokio::test]
async fn a_session_revoked_while_its_post_is_held_ends_at_once() {
    let harness = Harness::start().await;
    let owner = harness.member("held@example.com").await;
    let (_, mut stream, session) = Posted::open(&harness, &owner.token).await;
    let mut browser = Browser::default();
    browser.sign_in_by_code(&harness, "held@example.com").await;
    browser.prove(&harness, "held@example.com").await;

    let started = tokio::time::Instant::now();
    send(&mut stream, Some(&session), next_post(), &[], None).await;
    browser
        .submit(&harness, "/auth/sessions", "/auth/sessions/others", &[])
        .await;
    assert_eq!(answer(&mut stream).await.0, 404);
    assert!(started.elapsed() < crate::http::HOLD);
    harness.stop().await;
}
