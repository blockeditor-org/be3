use super::*;

/// An upstream that stopped reading holds a POST in the middle of a write: the session ends all the same, and lets go
/// of the connection.
#[tokio::test]
async fn a_session_ends_whatever_its_upstream_does() {
    let (session, reading, mut upstream) = session().await;
    tokio::spawn(Arc::clone(&session).read(reading));
    // More than the sockets between the two hold.
    let sent = vec![0; 32 << 20];
    let mut writing = std::pin::pin!(session.write(0, &sent));
    let stuck = tokio::time::timeout(Duration::ZERO, &mut writing).await;
    assert!(stuck.is_err(), "the sockets held it all");
    session.end();
    let written = tokio::time::timeout(Duration::from_secs(10), writing).await;
    assert_eq!(written, Ok(Err("the session ended".to_owned())));
    let closed = tokio::time::timeout(Duration::from_secs(10), async {
        while upstream.read(&mut [0; 4096]).await.is_ok_and(|n| n > 0) {}
    });
    assert!(closed.await.is_ok(), "the connection is still open");
}
