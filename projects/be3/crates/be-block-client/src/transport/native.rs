use std::collections::VecDeque;
use std::future::Future;
use std::time::Duration;

use be_block_protocol::MAX_FRAME_BYTES;
use tokio::time::Instant;

use super::Frame;

pub(crate) mod http;

pub(crate) use http::{post_once, request};

pub(crate) enum Writer {
    Socket(be_lib_net::SocketWriter),
    Channel(tokio::sync::mpsc::UnboundedSender<Vec<u8>>),
}

pub(crate) enum Reader {
    Socket(be_lib_net::SocketReader),
    Channel(tokio::sync::mpsc::UnboundedReceiver<Frame>),
}

pub(crate) fn spawn(future: impl Future<Output = ()> + Send + 'static) {
    tokio::spawn(future);
}

pub(crate) async fn connect(url: &str) -> Result<(Writer, Reader), crate::ClientError> {
    let opened = open(url).await.map_err(crate::ClientError::Disconnected)?;
    let (writer, reader) = opened;
    Ok(match latency().map_err(crate::ClientError::Disconnected)? {
        Some(latency) => delayed(writer, reader, latency / 2),
        None => (writer, reader),
    })
}

fn latency() -> Result<Option<Duration>, String> {
    let Ok(value) = std::env::var("BE_LATENCY") else {
        return Ok(None);
    };
    let milliseconds: u64 = value.trim().parse().map_err(|_| {
        format!("BE_LATENCY is {value:?}, and should be a round trip in milliseconds")
    })?;
    Ok((milliseconds > 0).then(|| Duration::from_millis(milliseconds)))
}

fn delayed(mut writer: Writer, mut reader: Reader, delay: Duration) -> (Writer, Reader) {
    let (sending, mut outbound) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    let (inbound, frames) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut sent: VecDeque<(Instant, Vec<u8>)> = VecDeque::new();
        let mut heard: VecDeque<(Instant, Frame)> = VecDeque::new();
        let mut reading = true;
        let mut writing = true;
        while writing || !sent.is_empty() {
            let due = [
                sent.front().map(|(at, _)| *at),
                heard.front().map(|(at, _)| *at),
            ]
            .into_iter()
            .flatten()
            .min();
            tokio::select! {
                bytes = outbound.recv(), if writing => match bytes {
                    Some(bytes) => sent.push_back((Instant::now() + delay, bytes)),
                    None => writing = false,
                },
                frame = reader.next(), if reading => match frame {
                    Some(Frame::Ping(payload)) => {
                        if writer.pong(payload).await.is_err() {
                            return;
                        }
                    }
                    frame => {
                        let frame = frame.unwrap_or(Frame::Closed);
                        reading = matches!(frame, Frame::Binary(_));
                        heard.push_back((Instant::now() + delay, frame));
                    }
                },
                () = tokio::time::sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() => {
                    let now = Instant::now();
                    while let Some((_, bytes)) = sent.pop_front_if(|(at, _)| *at <= now) {
                        if writer.send(bytes).await.is_err() {
                            let _ = inbound.send(Frame::Closed);
                            return;
                        }
                    }
                    while let Some((_, frame)) = heard.pop_front_if(|(at, _)| *at <= now) {
                        let _ = inbound.send(frame);
                    }
                }
            }
        }
    });
    (Writer::Channel(sending), Reader::Channel(frames))
}

async fn open(url: &str) -> Result<(Writer, Reader), String> {
    if url.starts_with("http://") || url.starts_with("https://") {
        let (writer, reader) = http::connect(url, crate::gateway_header(url)).await?;
        return Ok((Writer::Channel(writer), Reader::Channel(reader)));
    }
    socket(url, None).await
}

/// Opens a WebSocket to `url`, sending the gateway's authorization when it is a server's that
/// has one, or over a connection `dial` makes.
pub(crate) async fn socket(
    url: &str,
    dial: Option<&be_lib_net::Dial>,
) -> Result<(Writer, Reader), String> {
    let gateway: Vec<_> = crate::gateway_header(url).into_iter().collect();
    let (writer, reader) = be_lib_net::socket(url, &[], &gateway, dial, MAX_FRAME_BYTES).await?;
    Ok((Writer::Socket(writer), Reader::Socket(reader)))
}

impl Writer {
    pub(crate) async fn send(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        match self {
            Self::Socket(socket) => socket.send(bytes).await,
            Self::Channel(posts) => posts
                .send(bytes)
                .map_err(|_| "the connection closed".to_owned()),
        }
    }

    pub(crate) async fn pong(&mut self, payload: Vec<u8>) -> Result<(), String> {
        match self {
            Self::Socket(socket) => socket.pong(payload).await,
            Self::Channel(_) => Ok(()),
        }
    }
}

impl Reader {
    pub(crate) async fn next(&mut self) -> Option<Frame> {
        match self {
            Self::Socket(source) => Some(match source.next().await? {
                be_lib_net::Frame::Binary(bytes) => Frame::Binary(bytes),
                be_lib_net::Frame::Ping(payload) => Frame::Ping(payload),
                be_lib_net::Frame::Closed => Frame::Closed,
            }),
            Self::Channel(frames) => frames.recv().await,
        }
    }
}
