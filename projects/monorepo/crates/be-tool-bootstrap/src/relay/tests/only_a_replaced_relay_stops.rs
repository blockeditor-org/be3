use hyper_util::rt::{TokioExecutor, TokioIo};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

use super::*;
use crate::relay::{Authorization, FINISH_WITHIN, Served, ask_to_quit};

/// One that nobody replaces serves for as long as the machine is up; one that is replaced waits an hour for a call that
/// never ends, and no longer.
#[tokio::test(start_paused = true)]
async fn only_a_replaced_relay_stops() {
    let (asked, asking) = oneshot::channel();
    let asked = Mutex::new(Some(asked));
    let server = FakeServer::waiting(move |_, _| {
        asked.lock().unwrap().take().unwrap().send(()).unwrap();
        Box::pin(std::future::pending())
    });
    let served = Served::new(server, Authorization::new(None), "1".to_owned());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let serving = tokio::spawn(served.accept(listener));

    tokio::time::sleep(2 * FINISH_WITHIN).await;
    assert!(!serving.is_finished());
    // Sockets take real time.
    tokio::time::resume();

    let connection = TcpStream::connect(address).await.unwrap();
    let (mut calls, connection) =
        hyper::client::conn::http2::handshake(TokioExecutor::new(), TokioIo::new(connection))
            .await
            .unwrap();
    tokio::spawn(connection);
    let call = http::Request::post("http://relay/a.Build/Call").body(RelayBody::empty());
    let _call = tokio::spawn(calls.send_request(call.unwrap()));
    asking.await.unwrap();
    let start = tokio::time::Instant::now();
    ask_to_quit(&address.to_string()).await.unwrap();
    tokio::time::pause();
    serving.await.unwrap();
    assert!((FINISH_WITHIN..FINISH_WITHIN * 2).contains(&start.elapsed()));
}
