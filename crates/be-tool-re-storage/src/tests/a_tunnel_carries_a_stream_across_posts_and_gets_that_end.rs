use std::time::Duration;

use be_tool_bootstrap::relay::{
    Authorization,
    tunnel::{TUNNEL_PATH, Times, dial},
    upstream::Outer,
};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use super::*;
use crate::tunnel::Tunnel;

/// Each POST up and GET down ends within milliseconds, as a proxy's cut would end them: the stream goes on across
/// them whole.
#[tokio::test(flavor = "multi_thread")]
async fn a_tunnel_carries_a_stream_across_posts_and_gets_that_end() {
    let echo = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let echo_address = echo.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        while let Ok((connection, _)) = echo.accept().await {
            tokio::spawn(async move {
                let (mut reading, mut writing) = connection.into_split();
                let _ = tokio::io::copy(&mut reading, &mut writing).await;
            });
        }
    });
    let front = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let front_address = front.local_addr().unwrap().to_string();
    tokio::spawn(Tunnel::new(&echo_address, Duration::from_millis(20)).serve(front));

    let times = Times {
        up_life: Duration::from_millis(30),
        status_every: Duration::from_millis(10),
    };
    let conn = dial(
        Outer::plain(&front_address),
        TUNNEL_PATH,
        Authorization::new(None),
        times,
    )
    .await
    .unwrap();
    let (mut reading, mut writing) = tokio::io::split(conn);
    let mut want = vec![0u8; 24 << 20];
    getrandom::fill(&mut want).unwrap();
    let sent = want.clone();
    tokio::spawn(async move {
        for chunk in sent.chunks(100_000) {
            if writing.write_all(chunk).await.is_err() {
                return;
            }
        }
        // Kept open: the echo answers what it has.
        std::future::pending::<()>().await;
    });
    let mut got = vec![0u8; want.len()];
    reading.read_exact(&mut got).await.unwrap();
    assert!(got == want, "the stream came back different");
}
