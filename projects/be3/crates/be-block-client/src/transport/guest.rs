//! The transport in a guest (the block stack's instance): the `net` capability its spawner granted it (be3:capabilities), which its host answers
//! natively with be-lib-net's `Native` and in the browser with its
//! WebSocket and `fetch`. What it spawns runs on the guest's executor.

use std::{future::Future, rc::Rc};

use be_wasm_capabilities_api::net::{Failure, Header, Request, guest as net};

use super::Frame;
use crate::ClientError;

pub(crate) struct Writer(Rc<net::Socket>);

/// The most messages a socket reads ahead of the connection taking them.
const HEARD_AHEAD: usize = 16;

/// What the socket heard, taken from it by a task of its own: a connection drops a `next` it no
/// longer waits for (a `select!`), and a message the host answered that call with would be lost
/// with it, so only the task calls the socket's `next`, and nothing it heard is dropped.
pub(crate) struct Reader {
    heard: tokio::sync::mpsc::Receiver<Frame>,
    /// Dropped with the reader, which ends the task, so the socket closes once the writer goes too.
    _closing: tokio::sync::oneshot::Sender<()>,
}

/// Beside what the guest serves, whoever connected: a connection changes nothing itself, but wakes
/// who waits for what it heard.
pub(crate) fn spawn(future: impl Future<Output = ()> + 'static) {
    be_wasm_ops::guest::spawn_beside(future);
}

fn headers(headers: &[(String, String)]) -> Vec<Header> {
    headers
        .iter()
        .map(|(name, value)| Header {
            name: name.clone(),
            value: value.clone(),
        })
        .collect()
}

/// What a request to `url` carries for its server's gateway (`gateway_header`).
fn gateway(url: &str) -> Vec<Header> {
    crate::gateway_header(url)
        .map(|header| headers(&[header]))
        .unwrap_or_default()
}

/// Whatever the host answers, a request either answered or failed.
async fn fetch(request: Request) -> Result<be_wasm_capabilities_api::net::Response, Failure> {
    net::fetch(request)
        .await
        .unwrap_or_else(|error| Err(Failure::Failed(format!("the host answered {error:?}"))))
}

/// Posts `body` to `url`, past the server's `gateway` with the header of its token and
/// the cookie a browser keeps (projects/be3/guides/hosting.md), and answers the frames of the
/// answer.
pub(crate) async fn post_once(
    url: &str,
    gateway: Option<(String, String)>,
    body: &[u8],
) -> Result<Vec<Vec<u8>>, ClientError> {
    let token = gateway.is_some();
    let headers = headers(gateway.as_slice());
    let answered = fetch(Request {
        method: "POST".to_owned(),
        url: url.to_owned(),
        headers,
        body: body.to_vec(),
        limit: u64::MAX,
        cookies: true,
    })
    .await
    .map_err(|failure| ClientError::Disconnected(describe(&failure)))?;
    if answered.status != 200 {
        return Err(super::refused(answered.status, &answered.body, token));
    }
    super::frames(&answered.body).map_err(ClientError::Disconnected)
}

/// The longest refusal read to describe a failed request.
const REFUSAL_BYTES: usize = 16 * 1024;

/// Sends one `method` request to `url` and answers the body of a 2xx answer, refusing one longer
/// than `limit`.
pub(crate) async fn request(
    method: &str,
    url: &str,
    headers_sent: &[(String, String)],
    body: &[u8],
    limit: usize,
    _: Option<&crate::http::Dial>,
) -> Result<Vec<u8>, be_lib_net::http::Error> {
    use be_lib_net::http::Error;
    let answered = fetch(Request {
        method: method.to_owned(),
        url: url.to_owned(),
        headers: headers(headers_sent),
        body: body.to_vec(),
        limit: u64::try_from(limit).unwrap_or(u64::MAX),
        cookies: false,
    })
    .await
    .map_err(|failure| match failure {
        Failure::TooLarge => Error::TooLarge { limit },
        Failure::Invalid(why) => Error::Invalid(why),
        Failure::Failed(why) => Error::Failed(why),
        Failure::Other(failure) => Error::Failed(format!(
            "the host failed in a way this build does not know ({})",
            failure.id
        )),
    })?;
    if (200..300).contains(&answered.status) {
        return Ok(answered.body);
    }
    let message = &answered.body[..answered.body.len().min(REFUSAL_BYTES)];
    Err(Error::from_status(
        answered.status,
        String::from_utf8_lossy(message).trim().to_owned(),
    ))
}

/// Opens a socket to `url`. One that does not open says nothing of why, so a post asks whether the
/// gateway refuses this device. A browser's socket carries no header, only the cookie the gateway
/// gives for the token this device holds (projects/be3/guides/hosting.md): it is opened again once
/// that post fetched it.
pub(crate) async fn connect(url: &str) -> Result<(Writer, Reader), ClientError> {
    let opened = match open(url).await {
        Err(_) if fetched_cookie(url).await? => open(url).await,
        opened => opened,
    };
    opened.map_err(ClientError::Disconnected)
}

/// Whether a post to the server of the socket's `url` may have fetched the cookie its gateway gives a
/// browser for the token this device holds, or that the gateway refuses this device.
async fn fetched_cookie(url: &str) -> Result<bool, ClientError> {
    let headers = gateway(url);
    let token = !headers.is_empty();
    let answered = fetch(Request {
        method: "POST".to_owned(),
        url: crate::call_url(url.trim_end_matches("/api/be")),
        headers,
        body: Vec::new(),
        limit: REFUSAL_BYTES as u64,
        cookies: true,
    })
    .await;
    match answered {
        Ok(answered) if answered.status == 401 => Err(ClientError::Gateway { token }),
        // A browser keeps a cookie to itself. A host that shows it sent the token with the socket,
        // which failed for another reason, as it did where the server is down (a 5xx).
        Ok(answered) => Ok(token
            && answered.status < 500
            && !(answered.headers.iter())
                .any(|header| header.name.eq_ignore_ascii_case("set-cookie"))),
        Err(_) => Ok(false),
    }
}

async fn open(url: &str) -> Result<(Writer, Reader), String> {
    if !url.starts_with("ws://") && !url.starts_with("wss://") {
        return Err(format!("a guest speaks only websockets, not {url}"));
    }
    let socket = Rc::new(net::Socket::new(url.to_owned(), gateway(url)));
    socket
        .opened()
        .await
        .map_err(|error| format!("the host answered {error:?}"))??;
    // Bounded, so a connection that stops reading stops the socket being read, as a native one's
    // does.
    let (hearing, heard) = tokio::sync::mpsc::channel(HEARD_AHEAD);
    let (closing, mut closed) = tokio::sync::oneshot::channel::<()>();
    let listening = Rc::clone(&socket);
    spawn(async move {
        loop {
            let next = std::pin::pin!(listening.next());
            let frame = match futures_util::future::select(next, &mut closed).await {
                futures_util::future::Either::Left((Ok(Ok(Some(bytes))), _)) => {
                    Frame::Binary(bytes)
                }
                futures_util::future::Either::Left(_) => Frame::Closed,
                futures_util::future::Either::Right(_) => return,
            };
            let closed = matches!(frame, Frame::Closed);
            if hearing.send(frame).await.is_err() || closed {
                return;
            }
        }
    });
    Ok((
        Writer(socket),
        Reader {
            heard,
            _closing: closing,
        },
    ))
}

impl Writer {
    pub(crate) async fn send(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        self.0
            .send(bytes)
            .await
            .map_err(|error| format!("the host answered {error:?}"))?
    }
}

impl Reader {
    pub(crate) async fn next(&mut self) -> Option<Frame> {
        Some(self.heard.recv().await.unwrap_or(Frame::Closed))
    }
}

fn describe(failure: &Failure) -> String {
    match failure {
        Failure::TooLarge => "the answer was too large".to_owned(),
        Failure::Invalid(why) | Failure::Failed(why) => why.clone(),
        Failure::Other(failure) => format!(
            "the host failed in a way this build does not know ({})",
            failure.id
        ),
    }
}
