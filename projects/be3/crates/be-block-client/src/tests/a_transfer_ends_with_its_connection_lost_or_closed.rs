use super::*;

/// Bytes go to and from a store on connections of their own. A transfer that a silent store never
/// answers ends, unreachable, once the connection to the server does: closed on purpose or lost.
#[tokio::test]
async fn a_transfer_ends_with_its_connection_lost_or_closed() {
    let harness = Harness::start().await;
    let device = harness.owner("mover@example.com").await;
    let (relay, relayed) = relayed_device(&harness, &device).await;
    for lost in [false, true] {
        let connection = match lost {
            true => relayed.connection(),
            false => device.connection(),
        };
        let silent = connection.while_open(std::future::pending::<Result<(), ClientError>>());
        match lost {
            true => relay.cut(),
            false => connection.close(),
        }
        let ended = silent.await.expect_err("the transfer is cut short");
        assert!(ended.is_unreachable());
    }
}
