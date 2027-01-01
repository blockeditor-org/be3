use std::convert::Infallible;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;

use be_tool_bootstrap::relay::{
    Authorization,
    body::RequestBody,
    tunnel::Times,
    upstream::{Outer, Tunneled, UpRequest, Upstream},
};
use bytes::Bytes;
use http_body_util::{BodyExt as _, Full};
use hyper_util::rt::{TokioExecutor, TokioIo};

use super::*;
use crate::tunnel::Tunnel;

/// Calls made at once share one tunnel, in far fewer requests to its server than there are calls.
#[tokio::test(flavor = "multi_thread")]
async fn a_tunnel_multiplexes_http2_calls() {
    // The upstream: cleartext HTTP/2, answering each call with its path and body.
    let h2c = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let h2c_address = h2c.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        while let Ok((connection, _)) = h2c.accept().await {
            let service = hyper::service::service_fn(
                |request: http::Request<hyper::body::Incoming>| async move {
                    let path = request.uri().path().to_owned();
                    let body = request.into_body().collect().await.unwrap().to_bytes();
                    let mut answer = path.into_bytes();
                    answer.push(b':');
                    answer.extend_from_slice(&body);
                    let response = http::Response::builder()
                        .header("content-type", "application/grpc")
                        .body(Full::new(Bytes::from(answer)))
                        .unwrap();
                    Ok::<_, Infallible>(response)
                },
            );
            tokio::spawn(
                hyper::server::conn::http2::Builder::new(TokioExecutor::new())
                    .serve_connection(TokioIo::new(connection), service),
            );
        }
    });
    // The tunnel's server, counting the requests it is sent.
    let tunnel = Tunnel::new(&h2c_address, Duration::from_secs(240));
    let requests = Arc::new(AtomicUsize::new(0));
    let front = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let front_address = front.local_addr().unwrap().to_string();
    tokio::spawn({
        let requests = Arc::clone(&requests);
        async move {
            while let Ok((connection, _)) = front.accept().await {
                let (tunnel, requests) = (Arc::clone(&tunnel), Arc::clone(&requests));
                let service = hyper::service::service_fn(move |request| {
                    requests.fetch_add(1, Relaxed);
                    let tunnel = Arc::clone(&tunnel);
                    async move { Ok::<_, Infallible>(tunnel.handle(request).await) }
                });
                tokio::spawn(
                    hyper::server::conn::http1::Builder::new()
                        .serve_connection(TokioIo::new(connection), service),
                );
            }
        }
    });

    let upstream: Arc<dyn Upstream> = Tunneled::new(
        Outer::plain(&front_address),
        "build.server",
        Authorization::new(None),
        Times::default(),
    );
    const CALLS: usize = 500;
    let mut calls = Vec::new();
    for call in 0..CALLS {
        let upstream = Arc::clone(&upstream);
        calls.push(tokio::spawn(async move {
            let path = format!("/call/{call}");
            let response = upstream
                .send(UpRequest {
                    path: path.clone(),
                    headers: http::HeaderMap::new(),
                    body: RequestBody::Held(Bytes::from_static(b"body")),
                })
                .await
                .unwrap();
            let got = response.body.collect().await.unwrap().to_bytes();
            assert_eq!(got, format!("{path}:body"));
        }));
    }
    for call in calls {
        call.await.unwrap();
    }
    let made = requests.load(Relaxed);
    assert!(
        made < CALLS,
        "{CALLS} calls took {made} requests to the tunnel's server"
    );
}
