use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use tokio::net::TcpListener;

use super::*;
use crate::relay::Authorization;
use crate::relay::body::RequestBody;
use crate::relay::tunnel::Times;
use crate::relay::upstream::{Outer, Tunneled};

/// Opening a tunnel can take a minute to fail. The calls a build makes at once wait for that minute together, not
/// one after another.
#[tokio::test]
async fn calls_that_wait_for_one_tunnel_share_its_failure() {
    let front = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = front.local_addr().unwrap().to_string();
    let asked = Arc::new(AtomicUsize::new(0));
    let asking = Arc::clone(&asked);
    tokio::spawn(async move {
        while let Ok((mut connection, _)) = front.accept().await {
            asking.fetch_add(1, Relaxed);
            let _ = connection.read(&mut [0; 4096]).await;
            let refusal =
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = connection.write_all(refusal.as_bytes()).await;
        }
    });
    let upstream = Tunneled::new(
        Outer::plain(&address),
        "build.server",
        Authorization::new(None),
        Times::default(),
    );
    let mut calls = tokio::task::JoinSet::new();
    for _ in 0..50 {
        calls.spawn(Arc::clone(&upstream).send(UpRequest {
            path: "/call".to_owned(),
            headers: HeaderMap::new(),
            body: RequestBody::Held(Bytes::new()),
        }));
    }
    for answer in calls.join_all().await {
        let failure = answer.err().unwrap();
        assert!(failure.contains("404"), "{failure}");
    }
    assert_eq!(asked.load(Relaxed), 1);
}
