use super::*;
use crate::connection::{CALL_WAIT, PING_INTERVAL};
use be_block_protocol::{
    Organization, Query,
    server::__args::{SERVER_CAUGHT_UP, SERVER_PING, SERVER_READ},
};

/// The server answers pings meanwhile, ahead of what it works on.
#[tokio::test]
async fn a_read_the_server_is_long_at_work_on_is_waited_for() {
    let harness = Harness::start().await;
    let relay = harness.relay();
    let clock = Clock::manual();
    let connection = harness.connection(&relay.url(), &clock).await;
    relay.let_past(Arc::new(|method, _| method == SERVER_PING));
    relay.hold_requests_at(Arc::new(|method, _| method == SERVER_READ));
    let mut asked = relay.count(|method, _| method == SERVER_READ);
    let caught_up = relay.count(|method, _| method == SERVER_CAUGHT_UP);
    let asked_at = clock.now();
    let read = crate::ask(be_block_protocol::read::<Vec<Organization>, _>(
        &connection,
        None,
        Query::Organizations,
    ));
    asked.wait_for(|asked| *asked > 0).await.unwrap();

    // Each time the connection next has something to say, which the relay reads by itself: pings,
    // then whether the server caught up.
    let mut said = relay.count(|method, _| method == SERVER_PING || method == SERVER_CAUGHT_UP);
    let mut due = connection.due();
    while *caught_up.borrow() == 0 {
        let now = clock.now();
        let next = *due
            .wait_for(|due| *due > now && *due <= now + PING_INTERVAL)
            .await
            .unwrap();
        let before = *said.borrow_and_update();
        clock.advance(next - now);
        said.wait_for(|said| *said > before).await.unwrap();
    }
    // It gives up on neither the read nor the server.
    assert!(clock.now() >= asked_at + CALL_WAIT);
    let now = clock.now();
    due.wait_for(|due| *due > now && *due <= now + PING_INTERVAL)
        .await
        .unwrap();
    assert!(!connection.is_closed());

    relay.hold_requests(false);
    read.await.expect("it is answered in the end");
}
