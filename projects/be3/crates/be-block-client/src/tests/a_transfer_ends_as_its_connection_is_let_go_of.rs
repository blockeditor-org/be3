use super::*;

/// Bytes go to and from a store on connections of their own. One that a silent store never answers
/// ends, unreachable, once the connection to the server is closed on purpose.
#[tokio::test]
async fn a_transfer_ends_as_its_connection_is_let_go_of() {
    let harness = Harness::start().await;
    let device = harness.owner("mover@example.com").await;
    let connection = device.connection();
    let silent = connection.unless_let_go(std::future::pending::<Result<(), ClientError>>());
    connection.close();
    let ended = silent.await.expect_err("the transfer is cut short");
    assert!(ended.is_unreachable());
}
