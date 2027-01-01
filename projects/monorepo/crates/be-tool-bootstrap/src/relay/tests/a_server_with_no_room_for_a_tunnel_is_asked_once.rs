use super::*;
use crate::relay::Authorization;
use crate::relay::tunnel::{Times, dial};

/// A build learns at once that it has to try again later.
#[tokio::test]
async fn a_server_with_no_room_for_a_tunnel_is_asked_once() {
    let (outer, mut front) = front(|_| Some("507 Insufficient Storage")).await;
    let tunnel = dial(outer, Authorization::new(None), Times::default()).await;
    let error = tunnel.err().unwrap();
    assert!(error.contains("507"), "{error}");
    front.said("/__be3-tunnel/open").await;
    assert!(front.saying.try_recv().is_err(), "it is asked again");
}
