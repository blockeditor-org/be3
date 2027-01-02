use be_wasm_capabilities_api::host::{Fetching, Net, Socket, SocketEvent, SocketEvents};
use be_wasm_capabilities_api::net::{Failure, Header, Request, Response};
use tokio::sync::mpsc::UnboundedSender;

use crate::transport::{Frame, native::http};

/// The network a host grants a guest that reaches a server where no WebSocket can: one the
/// guest opens to the server carries its messages as posts do (`http_url`), and everything else
/// goes as `be_lib_net::Native` has it.
pub struct Posts {
    /// The server's `socket_url`.
    socket: String,
    posts: String,
    /// Where its posts run.
    runtime: tokio::runtime::Handle,
    rest: be_lib_net::Native,
}

impl Posts {
    pub fn to(server_url: &str, runtime: tokio::runtime::Handle) -> Self {
        Self {
            socket: crate::socket_url(server_url),
            posts: crate::http_url(server_url),
            runtime,
            rest: be_lib_net::Native::default(),
        }
    }
}

/// A session of posts, once it is open: what is sent before then waits for it.
struct Session(UnboundedSender<(Vec<u8>, Sent)>);

type Sent = Box<dyn FnOnce(Result<(), String>) + Send>;

fn closed() -> Result<(), String> {
    Err("the connection closed".to_owned())
}

impl Socket for Session {
    fn send(&mut self, message: Vec<u8>, done: Sent) {
        if let Err(unsent) = self.0.send((message, done)) {
            unsent.0.1(closed());
        }
    }
}

impl Net for Posts {
    fn connect(
        &self,
        url: String,
        headers: Vec<Header>,
        mut events: SocketEvents,
    ) -> Box<dyn Socket> {
        if url != self.socket {
            return self.rest.connect(url, headers, events);
        }
        let gateway = headers.into_iter().next();
        let posts = self.posts.clone();
        let (sending, mut sent) = tokio::sync::mpsc::unbounded_channel::<(Vec<u8>, Sent)>();
        self.runtime.spawn(async move {
            let gateway = gateway.map(|header| (header.name, header.value));
            let (posts, mut frames) = match http::connect(&posts, gateway).await {
                Ok(opened) => opened,
                Err(why) => return events(SocketEvent::Opened(Err(why))),
            };
            events(SocketEvent::Opened(Ok(())));
            loop {
                tokio::select! {
                    biased;
                    sent = sent.recv() => match sent {
                        Some((message, done)) => done(posts.send(message).or_else(|_| closed())),
                        // The guest let go of it, which ends the session.
                        None => return,
                    },
                    frame = frames.recv() => match frame {
                        Some(Frame::Binary(message)) => events(SocketEvent::Message(message)),
                        // A session of posts has none.
                        Some(Frame::Ping(_)) => {}
                        Some(Frame::Failed(why)) => return events(SocketEvent::Ended(Err(why))),
                        Some(Frame::Closed) | None => return events(SocketEvent::Ended(Ok(()))),
                    },
                }
            }
        });
        Box::new(Session(sending))
    }

    fn fetch(
        &self,
        request: Request,
        done: Box<dyn FnOnce(Result<Response, Failure>) + Send>,
    ) -> Fetching {
        self.rest.fetch(request, done)
    }
}
