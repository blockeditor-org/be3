use tokio::{io::AsyncWriteExt, sync::mpsc};

use be_lib_net::Io;
use be_lib_net::http::{
    BodyError, Moved, Moving, Stale, Target, read_body, read_head, while_moving,
};

use super::Frame;
use crate::ClientError;
use crate::transport::{framed, frames, refused};

const SESSION_HEADER: &str = "be3-session";
/// Which post of its session one is, so that the server knows one that another overtook.
const POST_HEADER: &str = "be3-post";
const BATCH_BYTES: usize = be_block_protocol::MAX_FRAME_BYTES;

/// Opens a session with the server whose posts go to `url`, each past its `gateway` with that
/// header.
pub(crate) async fn connect(
    url: &str,
    gateway: Option<(String, String)>,
) -> Result<
    (
        mpsc::UnboundedSender<Vec<u8>>,
        mpsc::UnboundedReceiver<Frame>,
    ),
    String,
> {
    let mut client = Client {
        target: Target::parse(url)?,
        gateway,
        session: None,
        posts: 0,
    };
    let stream = client.target.open(None).await?;
    let mut line = Line::closed();
    line.stream = Some(line.moving(stream));
    let (posts, outgoing) = mpsc::unbounded_channel::<Vec<u8>>();
    let (incoming, frames) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        if let Err(error) = client.carry(line, outgoing, &incoming).await {
            let _ = incoming.send(Frame::Failed(error));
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
    let client = Client {
        target: Target::parse(url).map_err(ClientError::Disconnected)?,
        gateway,
        session: None,
        posts: 0,
    };
    let mut line = Line::closed();
    let answer = client
        .post(&mut line, 0, body)
        .await
        .map_err(ClientError::Disconnected)??;
    Ok(answer.frames)
}

struct Client {
    target: Target,
    gateway: Option<(String, String)>,
    session: Option<String>,
    /// The number of the session's latest post.
    posts: u64,
}

/// A connection to the server, which carries one post after another.
struct Line {
    stream: Option<Box<dyn Io>>,
    moved: Moved,
}

/// What a post was answered.
struct Answer {
    session: Option<String>,
    frames: Vec<Vec<u8>>,
}

struct Response {
    status: u16,
    session: Option<String>,
    close: bool,
    body: Vec<u8>,
}

/// `first` and what waits behind it, as one post carries them.
fn batch(first: &[u8], outgoing: &mut mpsc::UnboundedReceiver<Vec<u8>>) -> Vec<u8> {
    let mut body = framed(first);
    while body.len() < BATCH_BYTES
        && let Ok(next) = outgoing.try_recv()
    {
        body.extend_from_slice(&framed(&next));
    }
    body
}

/// Hands on the frames of an answer, and says whether anyone still takes them.
fn hand_on(answer: Answer, incoming: &mpsc::UnboundedSender<Frame>) -> bool {
    let mut frames = answer.frames.into_iter();
    frames.all(|frame| incoming.send(Frame::Binary(frame)).is_ok())
}

impl Client {
    /// Carries the frames of `outgoing` to the server and hands what it says to `incoming`, until
    /// either is closed. `line` carries them, a post at a time. While there are none an empty post is
    /// out on a connection of its own, which the server holds until it has something to say: the
    /// next frames go past it on `line`, and its answer is read before theirs.
    async fn carry(
        &mut self,
        mut line: Line,
        mut outgoing: mpsc::UnboundedReceiver<Vec<u8>>,
        incoming: &mpsc::UnboundedSender<Frame>,
    ) -> Result<(), String> {
        let mut holding = Line::closed();
        // Opened beside the posts, so none waits for it.
        let mut opening = None;
        loop {
            let first = match outgoing.try_recv() {
                Ok(first) => first,
                Err(mpsc::error::TryRecvError::Disconnected) => return Ok(()),
                Err(mpsc::error::TryRecvError::Empty) if self.session.is_none() => {
                    match outgoing.recv().await {
                        Some(first) => first,
                        None => return Ok(()),
                    }
                }
                Err(mpsc::error::TryRecvError::Empty) if holding.stream.is_none() => {
                    let opened = opening.get_or_insert_with(|| {
                        let target = self.target.clone();
                        tokio::spawn(async move { target.open(None).await })
                    });
                    tokio::select! {
                        biased;
                        first = outgoing.recv() => match first {
                            Some(first) => first,
                            None => return Ok(()),
                        },
                        opened = opened => {
                            opening = None;
                            let stream = opened.map_err(|error| error.to_string())??;
                            holding.stream = Some(holding.moving(stream));
                            continue;
                        }
                    }
                }
                Err(mpsc::error::TryRecvError::Empty) => {
                    self.posts += 2;
                    let held = self.post(&mut holding, self.posts - 1, &[]);
                    tokio::pin!(held);
                    let first = tokio::select! {
                        biased;
                        answer = &mut held => {
                            if !hand_on(answer?.map_err(|refused| refused.to_string())?, incoming) {
                                return Ok(());
                            }
                            continue;
                        }
                        first = outgoing.recv() => match first {
                            Some(first) => first,
                            None => return Ok(()),
                        },
                    };
                    let body = batch(&first, &mut outgoing);
                    // What the held one is answered comes first, and waits for no long upload.
                    let (taken, sent) = tokio::join!(
                        async {
                            let answer = held.await?.map_err(|refused| refused.to_string())?;
                            Ok::<_, String>(hand_on(answer, incoming))
                        },
                        self.post(&mut line, self.posts, &body)
                    );
                    let sent = sent?.map_err(|refused| refused.to_string())?;
                    if !(taken? && hand_on(sent, incoming)) {
                        return Ok(());
                    }
                    continue;
                }
            };
            let body = batch(&first, &mut outgoing);
            self.posts += 1;
            let answer = self
                .post(&mut line, self.posts, &body)
                .await?
                .map_err(|refused| refused.to_string())?;
            if answer.session.is_some() {
                self.session.clone_from(&answer.session);
            }
            if !hand_on(answer, incoming) {
                return Ok(());
            }
        }
    }

    /// Posts `body` on `line`, as the session's post `number`, and returns what it is answered, or
    /// how a post outside any session was refused.
    async fn post(
        &self,
        line: &mut Line,
        number: u64,
        body: &[u8],
    ) -> Result<Result<Answer, ClientError>, String> {
        let moved = line.moved.clone();
        let response = while_moving(
            async {
                let reused = line.stream.is_some();
                match self.exchange(line, number, body).await {
                    Err(Stale) if reused => {
                        line.stream = None;
                        self.exchange(line, number, body).await
                    }
                    other => other,
                }
                .map_err(|Stale| "the server closed the connection".to_owned())?
            },
            &moved,
        )
        .await?;
        if response.close {
            line.stream = None;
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
        Ok(Ok(Answer {
            session: response.session,
            frames: frames(&response.body)?,
        }))
    }

    async fn exchange(
        &self,
        line: &mut Line,
        number: u64,
        body: &[u8],
    ) -> Result<Result<Response, String>, Stale> {
        let stream = match line.stream.take() {
            Some(stream) => stream,
            None => match self.target.open(None).await {
                Ok(stream) => line.moving(stream),
                Err(error) => return Ok(Err(error)),
            },
        };
        let stream = line.stream.insert(stream);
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
            head.push_str(&format!(
                "{SESSION_HEADER}: {session}\r\n{POST_HEADER}: {number}\r\n"
            ));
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

impl Line {
    fn closed() -> Self {
        Self {
            stream: None,
            moved: Moved::new(),
        }
    }

    fn moving(&self, inner: Box<dyn Io>) -> Box<dyn Io> {
        Box::new(Moving {
            inner,
            moved: self.moved.clone(),
        })
    }
}

async fn read_response(stream: &mut Box<dyn Io>) -> Result<Result<Response, String>, Stale> {
    let head = match read_head(stream).await? {
        Ok(head) => head,
        Err(error) => return Ok(Err(error)),
    };
    let close = head.close;
    let session = head.header(SESSION_HEADER).map(str::to_owned);
    let body = read_body(stream, head.framing, head.rest, usize::MAX).await;
    Ok(body.map_err(BodyError::message).map(|body| Response {
        status: head.status,
        session,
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

#[cfg(test)]
mod tests;
