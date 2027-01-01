//! The bodies the relay sends and reads: whole ones, ones streamed from a channel or a file, and gRPC messages read
//! from any of them.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom, Write as _};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use bytes::{Buf, Bytes, BytesMut};
use http::HeaderMap;
use http_body::{Body, Frame, SizeHint};
use http_body_util::BodyExt as _;
use tokio::sync::mpsc;

/// The most of a file read and held at once.
const CHUNK: usize = 256 << 10;

/// A body the relay sends: frames it holds, frames a task streams into a channel, whose sender dropped ends the body,
/// or a file, `left` bytes of which are still to come.
pub enum RelayBody {
    Frames(VecDeque<Frame<Bytes>>),
    Channel(mpsc::Receiver<Frame<Bytes>>),
    File {
        chunks: mpsc::Receiver<io::Result<Bytes>>,
        left: u64,
    },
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
    type Error = io::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<io::Result<Frame<Bytes>>>> {
        match self.get_mut() {
            Self::Frames(frames) => Poll::Ready(frames.pop_front().map(Ok)),
            Self::Channel(receiver) => receiver.poll_recv(context).map(|frame| frame.map(Ok)),
            Self::File { left: 0, .. } => Poll::Ready(None),
            Self::File { chunks, left } => chunks.poll_recv(context).map(|chunk| {
                let chunk = chunk.unwrap_or_else(|| Err(io::ErrorKind::UnexpectedEof.into()));
                if let Ok(chunk) = &chunk {
                    *left -= chunk.len() as u64;
                }
                Some(chunk.map(Frame::data))
            }),
        }
    }

    fn is_end_stream(&self) -> bool {
        match self {
            Self::Frames(frames) => frames.is_empty(),
            Self::Channel(_) => false,
            Self::File { left, .. } => *left == 0,
        }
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
            Self::File { left, .. } => SizeHint::with_exact(*left),
            _ => SizeHint::default(),
        }
    }
}

/// A call's whole request, which each attempt at the call sends from its start.
#[derive(Clone)]
pub enum RequestBody {
    Held(Bytes),
    Spooled(Arc<Spooled>),
}

impl RequestBody {
    pub fn stream(&self) -> RelayBody {
        match self {
            Self::Held(data) => RelayBody::data(data.clone()),
            Self::Spooled(spooled) => spooled.stream(),
        }
    }
}

/// A request that waits in a file: a blob buck2 uploads can be a linked binary of hundreds of megabytes, and it
/// uploads several at once.
pub struct Spooled {
    file: Mutex<File>,
    size: u64,
    /// The first and last of its messages, unframed.
    pub first: Bytes,
    pub last: Bytes,
}

impl Spooled {
    /// Reads a request's messages into a file.
    pub async fn read(body: ReadBody) -> Result<Arc<Self>, String> {
        let nowhere = |error: io::Error| format!("the upload has nowhere to wait: {error}");
        let mut file = unnamed_file().map_err(nowhere)?;
        let mut reader = MessageReader::new(body);
        let (mut size, mut first, mut last) = (0, None, Bytes::new());
        while let Some(framed) = reader
            .message()
            .await
            .map_err(|error| format!("reading the request: {error}"))?
        {
            size += framed.len() as u64;
            last = framed.slice(5..);
            first.get_or_insert_with(|| last.clone());
            file = tokio::task::spawn_blocking(move || file.write_all(&framed).map(|()| file))
                .await
                .map_err(|error| error.to_string())?
                .map_err(nowhere)?;
        }
        Ok(Arc::new(Self {
            file: Mutex::new(file),
            size,
            first: first.unwrap_or_default(),
            last,
        }))
    }

    fn stream(self: &Arc<Self>) -> RelayBody {
        let (sender, chunks) = mpsc::channel(1);
        let this = Arc::clone(self);
        tokio::spawn(async move {
            let mut from = 0;
            while from < this.size {
                let file = Arc::clone(&this);
                let read = tokio::task::spawn_blocking(move || file.chunk(from)).await;
                let chunk = read.unwrap_or_else(|error| Err(io::Error::other(error)));
                let length = chunk.as_ref().map_or(0, |chunk| chunk.len() as u64);
                if sender.send(chunk).await.is_err() || length == 0 {
                    return;
                }
                from += length;
            }
        });
        RelayBody::File {
            chunks,
            left: self.size,
        }
    }

    fn chunk(&self, from: u64) -> io::Result<Bytes> {
        let mut chunk = vec![0; CHUNK.min((self.size - from) as usize)];
        let mut file = self.file.lock().unwrap();
        file.seek(SeekFrom::Start(from))?;
        file.read_exact(&mut chunk)?;
        Ok(chunk.into())
    }
}

/// A file with no name, which the system frees with its last handle, so a relay that is killed leaves nothing. It is
/// beside the relay itself, which is on a disk: the system's temporary directory may be in memory.
fn unnamed_file() -> io::Result<File> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = format!(
        "write-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let path = std::env::current_exe()?.with_file_name(name);
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)?;
    std::fs::remove_file(&path)?;
    Ok(file)
}

/// A body read from the server or from buck2, its errors in words.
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
