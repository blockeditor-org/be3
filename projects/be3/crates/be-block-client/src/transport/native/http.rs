use tokio::{io::AsyncWriteExt, sync::mpsc};

use be_lib_net::Io;
use be_lib_net::http::{
    BodyError, Moved, Moving, Stale, Target, read_body, read_head, while_moving,
};

use super::Frame;
use crate::ClientError;
use crate::transport::{framed, frames, refused};

const SESSION_HEADER: &str = "be3-session";
/// Set on an answer when the server has more to send, or frames still to carry out; the client
/// posts again at once.
const MORE_HEADER: &str = "be3-more";
const BATCH_BYTES: usize = be_block_protocol::MAX_FRAME_BYTES;

pub(super) async fn connect(
    url: &str,
) -> Result<
    (
        mpsc::UnboundedSender<Vec<u8>>,
        mpsc::UnboundedReceiver<Frame>,
    ),
    String,
> {
    let mut client = Client {
        target: Target::parse(url)?,
        gateway: crate::gateway_header(url),
        stream: None,
        session: None,
        moved: Moved::new(),
    };
    let stream = client.target.open(None).await?;
    client.stream = Some(client.moving(stream));
    let (posts, mut outgoing) = mpsc::unbounded_channel::<Vec<u8>>();
    let (incoming, frames) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut more = false;
        loop {
            let mut body = match more {
                true => Vec::new(),
                false => match outgoing.recv().await {
                    Some(first) => framed(&first),
                    None => return,
                },
            };
            while body.len() < BATCH_BYTES {
                let Ok(next) = outgoing.try_recv() else {
                    break;
                };
                body.extend_from_slice(&framed(&next));
            }
            let moved = client.moved.clone();
            let answered = while_moving(client.post(&body), &moved)
                .await
                .and_then(|answer| answer.map_err(|refused| refused.to_string()));
            match answered {
                Ok((answer, further)) => {
                    more = further;
                    for frame in answer {
                        if incoming.send(Frame::Binary(frame)).is_err() {
                            return;
                        }
                    }
                }
                Err(error) => {
                    let _ = incoming.send(Frame::Failed(error));
                    return;
                }
            }
        }
    });
    Ok((posts, frames))
}

/// Posts `body` to `url` once, past its server's `gateway` with that header, on a connection of its
/// own, and answers the frames of the answer.
pub(crate) async fn post_once(
    url: &str,
    gateway: Option<(String, String)>,
    body: &[u8],
) -> Result<Vec<Vec<u8>>, ClientError> {
    let mut client = Client {
        target: Target::parse(url).map_err(ClientError::Disconnected)?,
        gateway,
        stream: None,
        session: None,
        moved: Moved::new(),
    };
    let moved = client.moved.clone();
    let (frames, _) = while_moving(client.post(body), &moved)
        .await
        .map_err(ClientError::Disconnected)??;
    Ok(frames)
}

/// The frames a post was answered, and whether the server has more.
type Answered = (Vec<Vec<u8>>, bool);

struct Client {
    target: Target,
    gateway: Option<(String, String)>,
    stream: Option<Box<dyn Io>>,
    session: Option<String>,
    moved: Moved,
}

struct Response {
    status: u16,
    session: Option<String>,
    more: bool,
    close: bool,
    body: Vec<u8>,
}

impl Client {
    fn moving(&self, inner: Box<dyn Io>) -> Box<dyn Io> {
        Box::new(Moving {
            inner,
            moved: self.moved.clone(),
        })
    }

    /// Posts `body` and returns the frames answered, and whether the server has more, or how a
    /// post outside any session was refused.
    async fn post(&mut self, body: &[u8]) -> Result<Result<Answered, ClientError>, String> {
        let reused = self.stream.is_some();
        let response = match self.exchange(body).await {
            Err(Stale) if reused => {
                self.stream = None;
                self.exchange(body).await
            }
            other => other,
        }
        .map_err(|Stale| "the server closed the connection".to_owned())??;
        if response.close {
            self.stream = None;
        }
        if response.status != 200 {
            if self.session.is_none() {
                let token = self.gateway.is_some();
                return Ok(Err(refused(response.status, &response.body, token)));
            }
            return Err(format!(
                "the server answered {}: {}",
                response.status,
                String::from_utf8_lossy(&response.body)
            ));
        }
        if let Some(session) = response.session {
            self.session = Some(session);
        }
        Ok(Ok((frames(&response.body)?, response.more)))
    }

    async fn exchange(&mut self, body: &[u8]) -> Result<Result<Response, String>, Stale> {
        let stream = match self.stream.take() {
            Some(stream) => stream,
            None => match self.target.open(None).await {
                Ok(stream) => self.moving(stream),
                Err(error) => return Ok(Err(error)),
            },
        };
        let stream = self.stream.insert(stream);
        let mut head = format!(
            "POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n",
            self.target.path,
            self.target.host_header(),
            body.len()
        );
        if let Some((name, token)) = &self.gateway {
            head.push_str(&format!("{name}: {token}\r\n"));
        }
        if let Some(session) = &self.session {
            head.push_str(&format!("{SESSION_HEADER}: {session}\r\n"));
        }
        head.push_str("\r\n");
        if stream.write_all(head.as_bytes()).await.is_err()
            || stream.write_all(body).await.is_err()
            || stream.flush().await.is_err()
        {
            return Err(Stale);
        }
        read_response(stream).await
    }
}

async fn read_response(stream: &mut Box<dyn Io>) -> Result<Result<Response, String>, Stale> {
    let head = match read_head(stream).await? {
        Ok(head) => head,
        Err(error) => return Ok(Err(error)),
    };
    let close = head.close;
    let session = head.header(SESSION_HEADER).map(str::to_owned);
    let more = head.header(MORE_HEADER).is_some();
    let body = read_body(stream, head.framing, head.rest, usize::MAX).await;
    Ok(body.map_err(BodyError::message).map(|body| Response {
        status: head.status,
        session,
        more,
        close,
        body,
    }))
}

/// Sends one `method` request to `url` with `headers` and `body`, as be-lib-net's `request` does,
/// with the gateway's authorization when `url` is a server's that has one, as on every other
/// request to it.
pub(crate) async fn request(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
    limit: usize,
    dial: Option<&be_lib_net::Dial>,
) -> Result<Vec<u8>, be_lib_net::http::Error> {
    let mut sent: Vec<_> = crate::gateway_header(url).into_iter().collect();
    sent.extend_from_slice(headers);
    be_lib_net::http::request(method, url, &sent, body, limit, dial).await
}
