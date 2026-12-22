use super::*;
use crate::connection::{ANSWER_WAIT, PING_INTERVAL, PONG_WAIT};

/// A request that hears nothing back pings at once instead of at the idle ping, and the
/// connection closes once that ping goes unanswered too: sooner than an idle connection would.
#[tokio::test]
async fn a_request_on_a_link_gone_silent_fails_without_waiting_for_the_idle_ping() {
    let harness = Harness::start().await;
    let server = harness
        .url
        .trim_start_matches("ws://")
        .parse()
        .expect("the server listens on an address");
    let relay = be_block_fault_relay::Relay::start(server);
    let clock = Clock::manual();
    let connection = harness.connection(&relay.url(), &clock).await;

    relay.stall();
    let answer = crate::ask(be_block_protocol::read::<
        Vec<be_block_protocol::Organization>,
        _,
    >(
        &connection, None, be_block_protocol::Query::Organizations
    ));
    let mut pings =
        relay.count(|method, _| method == be_block_protocol::server::__args::SERVER_PING);
    let mut due = connection.due();
    due.wait_for(|due| *due < clock.now() + PING_INTERVAL)
        .await
        .unwrap();
    clock.advance(ANSWER_WAIT);
    pings.wait_for(|pings| *pings > 0).await.unwrap();
    clock.advance(PONG_WAIT);

    assert!(
        matches!(answer.await, Err(ClientError::Disconnected(_))),
        "the request failed once the server missed the early ping"
    );
    assert!(connection.is_closed());
}
