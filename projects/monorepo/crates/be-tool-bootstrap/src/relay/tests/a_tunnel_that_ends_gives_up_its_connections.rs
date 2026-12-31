use super::*;
use crate::relay::Authorization;
use crate::relay::tunnel::{Times, dial};

/// A server that a cut leaves silent answers neither of a tunnel's long requests, ever, and only so many connections
/// may be open.
#[tokio::test]
async fn a_tunnel_that_ends_gives_up_its_connections() {
    let (outer, mut front) = front(|path| match path {
        "/__be3-tunnel/stream" | "/__be3-tunnel/down" => None,
        _ => Some("200 OK"),
    })
    .await;
    let tunnel = dial(outer, Authorization::new(None), Times::default()).await;
    let tunnel = tunnel.unwrap_or_else(|error| panic!("{error}"));
    let long = ["/__be3-tunnel/stream", "/__be3-tunnel/down"];
    for path in long {
        front.said(path).await;
    }
    drop(tunnel);
    for path in long {
        front.said(&format!("{path} ended")).await;
    }
}
