//! The bodies the relay sends and reads: whole ones, ones streamed from a channel, and gRPC messages read from either.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::{Buf, Bytes, BytesMut};
use http::HeaderMap;
use http_body::{Body, Frame, SizeHint};
use http_body_util::BodyExt as _;
use tokio::sync::mpsc;

/// A body the relay sends: frames it holds, or frames a task streams into a channel. Dropping the channel's sender
/// ends the body.
pub enum RelayBody {
    Frames(VecDeque<Frame<Bytes>>),
    Channel(mpsc::Receiver<Frame<Bytes>>),
}

impl RelayBody {
    pub fn empty() -> Self {
        Self::Frames(VecDeque::new())
    }

    pub fn data(data: Bytes) -> Self {
        Self::Frames(VecDeque::from([Frame::data(data)]))
    }

    pub fn with_trailers(data: Bytes, trailers: HeaderMap) -> Self {
        let mut frames = VecDeque::new();
        if !data.is_empty() {
            frames.push_back(Frame::data(data));
        }
        frames.push_back(Frame::trailers(trailers));
        Self::Frames(frames)
    }

    /// A body streamed from what is sent on the returned channel, at most `depth` frames ahead.
    pub fn channel(depth: usize) -> (mpsc::Sender<Frame<Bytes>>, Self) {
        let (sender, receiver) = mpsc::channel(depth);
        (sender, Self::Channel(receiver))
    }
}

impl Body for RelayBody {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        match self.get_mut() {
            Self::Frames(frames) => Poll::Ready(frames.pop_front().map(Ok)),
            Self::Channel(receiver) => receiver.poll_recv(context).map(|frame| frame.map(Ok)),
        }
    }

    fn is_end_stream(&self) -> bool {
        matches!(self, Self::Frames(frames) if frames.is_empty())
    }

    fn size_hint(&self) -> SizeHint {
        match self {
            Self::Frames(frames) if frames.iter().all(Frame::is_data) => SizeHint::with_exact(
                frames
                    .iter()
                    .filter_map(Frame::data_ref)
                    .map(|data| data.len() as u64)
                    .sum(),
            ),
            _ => SizeHint::default(),
        }
    }
}

/// A body read from the server, its errors in words.
pub type ReadBody = http_body_util::combinators::UnsyncBoxBody<Bytes, String>;

pub fn read_body<B>(body: B) -> ReadBody
where
    B: Body<Data = Bytes> + Send + 'static,
    B::Error: std::fmt::Display,
{
    body.map_err(|error| error.to_string()).boxed_unsync()
}

/// Reads whole gRPC messages from a body, and keeps its trailers.
pub struct MessageReader {
    body: ReadBody,
    buffer: BytesMut,
    pub trailers: Option<HeaderMap>,
    ended: bool,
}

impl MessageReader {
    pub fn new(body: ReadBody) -> Self {
        Self {
            body,
            buffer: BytesMut::new(),
            trailers: None,
            ended: false,
        }
    }

    /// Fills the buffer to `wanted` bytes; false when the body ended first.
    async fn fill(&mut self, wanted: usize) -> Result<bool, String> {
        while self.buffer.len() < wanted {
            if self.ended {
                return Ok(false);
            }
            match self.body.frame().await {
                None => self.ended = true,
                Some(Err(error)) => return Err(error),
                Some(Ok(frame)) => match frame.into_data() {
                    Ok(data) => self.buffer.extend_from_slice(&data),
                    Err(frame) => {
                        if let Ok(trailers) = frame.into_trailers() {
                            self.trailers = Some(trailers);
                        }
                    }
                },
            }
        }
        Ok(true)
    }

    /// The next whole message, framed; `None` at the end of the body. A message cut short is an error, and none of
    /// it is returned.
    pub async fn message(&mut self) -> Result<Option<Bytes>, String> {
        if !self.fill(5).await? {
            if self.buffer.is_empty() {
                return Ok(None);
            }
            return Err("unexpected EOF".to_owned());
        }
        let length = u32::from_be_bytes([
            self.buffer[1],
            self.buffer[2],
            self.buffer[3],
            self.buffer[4],
        ]) as usize;
        if !self.fill(5 + length).await? {
            return Err("unexpected EOF".to_owned());
        }
        Ok(Some(self.buffer.split_to(5 + length).freeze()))
    }

    /// Reads the rest of the body, for its trailers.
    pub async fn finish(&mut self) {
        while !self.ended {
            match self.body.frame().await {
                None | Some(Err(_)) => self.ended = true,
                Some(Ok(frame)) => {
                    if let Ok(trailers) = frame.into_trailers() {
                        self.trailers = Some(trailers);
                    }
                }
            }
        }
        self.buffer.clear();
    }

    /// Up to `limit` bytes of the body, for an error's page.
    pub async fn page(mut self, limit: usize) -> String {
        let _ = self.fill(limit).await;
        let mut page = self.buffer.split_to(self.buffer.len().min(limit));
        let text = String::from_utf8_lossy(page.chunk()).trim().to_owned();
        page.clear();
        text
    }
}
