use super::*;
use crate::connection::CALL_WAIT;
use be_block_protocol::{Organization, Query, server::__args::SERVER_READ};

/// The server answers all but one read: that one fails after a while, and one asked later is not
/// held against it, nor is the connection given up.
#[tokio::test]
async fn a_read_the_server_never_answers_fails_while_its_connection_goes_on() {
    let harness = Harness::start().await;
    let relay = harness.relay();
    let clock = Clock::manual();
    let connection = harness.connection(&relay.url(), &clock).await;
    let read = || {
        crate::ask(be_block_protocol::read::<Vec<Organization>, _>(
            &connection,
            None,
            Query::Organizations,
        ))
    };

    let mut lost = relay.count(|method, _| method == SERVER_READ);
    relay.lose(Some(Arc::new(|method, _| method == SERVER_READ)));
    let asked = clock.now();
    let unanswered = read();
    lost.wait_for(|lost| *lost > 0).await.unwrap();
    relay.lose(None);

    // Pinged and heard from, so the connection lives past the wait.
    let mut due = connection.due();
    for _ in 0..5 {
        clock.advance(CALL_WAIT / 6);
        read().await.expect("a read asked later is answered");
        due.wait_for(|due| *due <= asked + CALL_WAIT).await.unwrap();
    }
    clock.advance(CALL_WAIT / 6);
    assert!(matches!(unanswered.await, Err(ClientError::Unanswered)));
    assert!(!connection.is_closed());
    read().await.expect("the connection goes on");
}
