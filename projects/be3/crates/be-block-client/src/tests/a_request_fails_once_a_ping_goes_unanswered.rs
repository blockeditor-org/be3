use super::*;
use crate::connection::{PING_INTERVAL, PONG_WAIT};

#[tokio::test]
async fn a_request_fails_once_a_ping_goes_unanswered() {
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
    clock.advance(PING_INTERVAL);
    pings.wait_for(|pings| *pings > 0).await.unwrap();
    clock.advance(PONG_WAIT);

    assert!(
        matches!(answer.await, Err(ClientError::Disconnected(_))),
        "the request failed once the server missed a ping"
    );
    assert!(connection.is_closed());
}
