//! Networks for guests in rounds (plans/a_deterministic_test_host.md, Capabilities on the
//! scheduler), whose answers never depend on how fast another thread ran: `Echo` answers in the
//! step that asked, on the guest's own thread; `Memory` reaches a server in process over streams
//! in memory, on the runtime the rounds poll.

use be_wasm_capabilities_api::{
    host::{Net, Socket, SocketEvent, SocketEvents},
    net::{Failure, Header, Request, Response},
};

/// An in-memory peer that echoes: a socket opens at once and hears back each message it sends,
/// and a fetch is answered with its own headers and body, status 200.
#[derive(Clone, Copy, Debug, Default)]
pub struct Echo;

impl Net for Echo {
    fn connect(
        &self,
        _url: String,
        _headers: Vec<Header>,
        mut events: SocketEvents,
    ) -> Box<dyn Socket> {
        events(SocketEvent::Opened(Ok(())));
        Box::new(Echoing { events })
    }

    fn fetch(&self, request: Request, done: Box<dyn FnOnce(Result<Response, Failure>) + Send>) {
        done(Ok(Response {
            status: 200,
            headers: request.headers,
            body: request.body,
        }));
    }
}

struct Echoing {
    events: SocketEvents,
}

impl Socket for Echoing {
    fn send(&mut self, message: Vec<u8>, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
        done(Ok(()));
        (self.events)(SocketEvent::Message(message));
    }
}

/// A connection in memory to the server a `Polled` runtime runs (`Memory`'s connector): one of
/// its streams, or None once it stopped listening.
pub type Connect = std::sync::Arc<dyn Fn() -> Option<tokio::io::DuplexStream> + Send + Sync>;

/// The network as streams in memory to a server in process (plans/a_deterministic_test_host.md,
/// The server inside): each socket a websocket and each fetch one HTTP/1.1 exchange over a new
/// connection `connect` makes, both run on `runtime`, a `Polled` runtime's, so what they hear
/// reaches the guest as the rounds poll it, never when a thread happened to finish.
#[derive(Clone)]
pub struct Memory {
    connect: Connect,
    runtime: tokio::runtime::Handle,
}

impl Memory {
    pub fn new(connect: Connect, runtime: tokio::runtime::Handle) -> Self {
        Self { connect, runtime }
    }
}

type Sent = Box<dyn FnOnce(Result<(), String>) + Send>;

/// A socket in memory: what its instance sends, carried to the task that holds the websocket.
struct MemorySocket(tokio::sync::mpsc::UnboundedSender<(Vec<u8>, Sent)>);

impl Socket for MemorySocket {
    fn send(&mut self, message: Vec<u8>, done: Sent) {
        if let Err(tokio::sync::mpsc::error::SendError((_, done))) = self.0.send((message, done)) {
            done(Err("the socket closed".to_owned()));
        }
    }
}

impl Net for Memory {
    fn connect(
        &self,
        url: String,
        headers: Vec<Header>,
        mut events: SocketEvents,
    ) -> Box<dyn Socket> {
        use futures_util::{SinkExt, StreamExt};
        use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
        let (sending, mut outbound) = tokio::sync::mpsc::unbounded_channel::<(Vec<u8>, Sent)>();
        let connect = std::sync::Arc::clone(&self.connect);
        self.runtime.spawn(async move {
            let opened = async {
                let mut request = url.into_client_request().map_err(|error| error.to_string())?;
                for header in headers {
                    let name = http::HeaderName::from_bytes(header.name.as_bytes())
                        .map_err(|error| error.to_string())?;
                    let value = http::HeaderValue::from_str(&header.value)
                        .map_err(|error| error.to_string())?;
                    request.headers_mut().insert(name, value);
                }
                let stream = connect().ok_or("the server in process is not listening")?;
                tokio_tungstenite::client_async(request, stream)
                    .await
                    .map(|(socket, _)| socket)
                    .map_err(|error| error.to_string())
            };
            let socket = match opened.await {
                Ok(socket) => socket,
                Err(error) => {
                    events(SocketEvent::Opened(Err(error)));
                    outbound.close();
                    while let Some((_, done)) = outbound.recv().await {
                        done(Err("the socket did not open".to_owned()));
                    }
                    return;
                }
            };
            events(SocketEvent::Opened(Ok(())));
            let (mut writer, mut reader) = socket.split();
            loop {
                tokio::select! {
                    // In a fixed order: what the instance sent goes before what it hears.
                    biased;
                    sent = outbound.recv() => match sent {
                        Some((message, done)) => done(
                            writer
                                .send(Message::Binary(message))
                                .await
                                .map_err(|error| error.to_string()),
                        ),
                        // Its instance let go of it: dropping the writer closes it.
                        None => return,
                    },
                    heard = reader.next() => match heard {
                        Some(Ok(Message::Binary(message))) => events(SocketEvent::Message(message)),
                        // tungstenite answers pings itself as it reads.
                        Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Text(_) | Message::Frame(_))) => {}
                        Some(Err(error)) => {
                            events(SocketEvent::Ended(Err(error.to_string())));
                            return;
                        }
                        Some(Ok(Message::Close(_))) | None => {
                            events(SocketEvent::Ended(Ok(())));
                            return;
                        }
                    },
                }
            }
        });
        Box::new(MemorySocket(sending))
    }

    fn fetch(&self, request: Request, done: Box<dyn FnOnce(Result<Response, Failure>) + Send>) {
        let connect = std::sync::Arc::clone(&self.connect);
        self.runtime.spawn(async move {
            done(exchange(&*connect, request).await);
        });
    }
}

/// One HTTP/1.1 exchange of `request` over a new connection `connect` makes.
async fn exchange(
    connect: &(dyn Fn() -> Option<tokio::io::DuplexStream> + Send + Sync),
    request: Request,
) -> Result<Response, Failure> {
    let uri: http::Uri = request
        .url
        .parse()
        .map_err(|error: http::uri::InvalidUri| Failure::Invalid(error.to_string()))?;
    let mut sent = http::Request::builder()
        .method(request.method.as_str())
        .uri(uri.path_and_query().map_or("/", |path| path.as_str()));
    if let Some(host) = uri.authority() {
        sent = sent.header(http::header::HOST, host.as_str());
    }
    for header in &request.headers {
        sent = sent.header(header.name.as_str(), header.value.as_str());
    }
    let sent = sent
        .body(Body(Some(bytes::Bytes::from(request.body))))
        .map_err(|error| Failure::Invalid(error.to_string()))?;
    let stream = connect()
        .ok_or_else(|| Failure::Failed("the server in process is not listening".to_owned()))?;
    let failed = |error: hyper::Error| Failure::Failed(error.to_string());
    let (mut sender, connection) =
        hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(stream))
            .await
            .map_err(failed)?;
    tokio::spawn(connection);
    let answer = sender.send_request(sent).await.map_err(failed)?;
    let status = answer.status().as_u16();
    let headers = answer
        .headers()
        .iter()
        .map(|(name, value)| Header {
            name: name.as_str().to_owned(),
            value: String::from_utf8_lossy(value.as_bytes()).into_owned(),
        })
        .collect();
    let limit = usize::try_from(request.limit).unwrap_or(usize::MAX);
    let mut incoming = answer.into_body();
    let mut body = Vec::new();
    while let Some(frame) = std::future::poll_fn(|context| {
        hyper::body::Body::poll_frame(std::pin::Pin::new(&mut incoming), context)
    })
    .await
    {
        if let Ok(data) = frame.map_err(failed)?.into_data() {
            body.extend_from_slice(&data);
            if body.len() > limit {
                return Err(Failure::TooLarge);
            }
        }
    }
    Ok(Response {
        status,
        headers,
        body,
    })
}

/// A request's body: its bytes in one frame.
struct Body(Option<bytes::Bytes>);

impl hyper::body::Body for Body {
    type Data = bytes::Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        mut self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<hyper::body::Frame<bytes::Bytes>, std::convert::Infallible>>>
    {
        std::task::Poll::Ready(self.0.take().map(|data| Ok(hyper::body::Frame::data(data))))
    }
}
