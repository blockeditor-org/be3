use super::*;
use crate::connection::CALL_WAIT;
use be_block_protocol::{Organization, Query, server::__args::SERVER_WRITE};

/// The server answers pings and reads, and all but one call that changes something: asked again it
/// might be done twice, so the connection is taken for gone, and what it did is told as in doubt.
#[tokio::test]
async fn what_changes_something_and_is_never_answered_ends_its_connection() {
    let harness = Harness::start().await;
    let relay = harness.relay();
    let clock = Clock::manual();
    let connection = harness.connection(&relay.url(), &clock).await;

    let mut lost = relay.count(|method, _| method == SERVER_WRITE);
    relay.lose(Some(Arc::new(|method, _| method == SERVER_WRITE)));
    let asked = clock.now();
    let written = be_block_protocol::write_all::<(), _>(&connection, None, Vec::new());
    lost.wait_for(|lost| *lost > 0).await.unwrap();

    // Pinged and heard from, so the connection lives until then.
    let mut due = connection.due();
    for _ in 0..5 {
        clock.advance(CALL_WAIT / 6);
        let read = crate::ask(be_block_protocol::read::<Vec<Organization>, _>(
            &connection,
            None,
            Query::Organizations,
        ));
        read.await.expect("a read is answered");
        due.wait_for(|due| *due <= asked + CALL_WAIT).await.unwrap();
    }
    assert!(!connection.is_closed());
    clock.advance(CALL_WAIT / 6);
    assert!(written.await.is_err());
    assert!(connection.is_closed());
}
