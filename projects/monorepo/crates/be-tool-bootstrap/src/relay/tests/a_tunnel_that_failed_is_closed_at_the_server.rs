use super::*;
use crate::relay::Authorization;
use crate::relay::tunnel::{Times, dial};

/// The server holds only so many sessions, and one nobody closes until it has been idle for ten minutes.
#[tokio::test]
async fn a_tunnel_that_failed_is_closed_at_the_server() {
    let (outer, mut front) = front(|path| match path {
        "/__be3-tunnel/stream" => None,
        "/__be3-tunnel/down" => Some("410 Gone"),
        _ => Some("200 OK"),
    })
    .await;
    let tunnel = dial(outer, Authorization::new(None), Times::default()).await;
    let mut tunnel = tunnel.unwrap_or_else(|error| panic!("{error}"));
    let error = tunnel.read_u8().await.unwrap_err();
    assert!(error.to_string().contains("410"), "{error}");
    drop(tunnel);
    front.said("/__be3-tunnel/close").await;
}
