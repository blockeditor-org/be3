use hyper_util::rt::{TokioExecutor, TokioIo};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

use super::*;
use crate::relay::{Authorization, Served, ask_to_quit};

fn request(path: &str) -> http::Request<RelayBody> {
    http::Request::post(format!("http://relay{path}"))
        .body(RelayBody::data(frame(b"")))
        .unwrap()
}

/// Another version of the relay takes the address while a build's calls go on: none of them is refused before the
/// new one serves, and what is under way finishes.
#[tokio::test]
async fn a_replaced_relay_finishes_its_calls() {
    let (asked, asking) = oneshot::channel();
    let (finish, finished) = oneshot::channel::<()>();
    let once = Mutex::new(Some((asked, finished)));
    let server = FakeServer::waiting(move |path, _| {
        if path != "/a.Build/Long" {
            return Box::pin(async { Reply::messages(&[b"short"], 0, &[]) });
        }
        let (asked, finished) = once.lock().unwrap().take().unwrap();
        Box::pin(async move {
            asked.send(()).unwrap();
            finished.await.unwrap();
            Reply::messages(&[b"done"], 0, &[])
        })
    });
    let served = Served::new(server, Authorization::new(None), "1".to_owned());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let serving = tokio::spawn(served.accept(listener));

    let connection = TcpStream::connect(address).await.unwrap();
    let (mut calls, connection) =
        hyper::client::conn::http2::handshake(TokioExecutor::new(), TokioIo::new(connection))
            .await
            .unwrap();
    let connection = tokio::spawn(connection);
    let long = tokio::spawn(calls.send_request(request("/a.Build/Long")));
    asking.await.unwrap();

    let quitting = ask_to_quit(&address.to_string()).await.unwrap();
    let next = TcpListener::bind(address).await;
    next.expect("the address is still taken");
    // Until the next one serves, this one does.
    let short = calls.send_request(request("/a.Build/Short")).await.unwrap();
    let body = short.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body, frame(b"short"));

    drop(quitting);
    let sent_elsewhere =
        async { while calls.send_request(request("/a.Build/Short")).await.is_ok() {} };
    let sent_elsewhere = tokio::time::timeout(Duration::from_secs(10), sent_elsewhere).await;
    assert!(sent_elsewhere.is_ok(), "it takes calls for ever");
    assert!(!serving.is_finished(), "it left a call unanswered");
    finish.send(()).unwrap();
    let answer = long.await.unwrap().unwrap();
    let body = answer.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body, frame(b"done"));
    // It ends its connections itself: buck2 keeps its own open.
    let ended = tokio::time::timeout(Duration::from_secs(10), async {
        serving.await.unwrap();
        let _ = connection.await;
    });
    ended.await.expect("it still runs");
}
