//! The native transport as the network a host serves the sandbox instances it grants `net`
//! (be3:capabilities): the same WebSockets, through
//! `HTTPS_PROXY` and trusting `tls_config`'s roots, and the same requests, as this crate's own
//! connections make, to whatever URL and with whatever headers the instance gives
//! (projects/be3/decisions/plugins_are_trusted_for_now.md). Each runs on one runtime of the process's, or,
//! dialing (`Native::dialing`), over connections a dialer makes, on the runtime it is given.

use std::sync::LazyLock;

use be_wasm_capabilities_api::{
    host::{Net, Socket, SocketEvent, SocketEvents},
    net::{Failure, Header, Request, Response},
};

use crate::transport::{self, Frame};

/// Where every socket and request runs.
static RUNTIME: LazyLock<Result<tokio::runtime::Runtime, String>> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .thread_name("be-net")
        .enable_all()
        .build()
        .map_err(|error| format!("the network's runtime could not start: {error}"))
});

/// The network as this process reaches it natively, or over connections a dialer makes
/// (`dialing`).
#[derive(Clone, Default)]
pub struct Native {
    dialing: Option<(crate::Dial, tokio::runtime::Handle)>,
}

impl Native {
    /// Every socket and request over a connection `dial` makes, whatever its URL's host, run on
    /// `runtime`: a server in process, reached over streams in memory on the runtime the
    /// deterministic test host polls (projects/be3/guides/test_host.md, The server inside).
    pub fn dialing(dial: crate::Dial, runtime: tokio::runtime::Handle) -> Self {
        Self {
            dialing: Some((dial, runtime)),
        }
    }

    /// The runtime its sockets and requests run on, and what dials their connections, if not
    /// their hosts.
    fn runtime(&self) -> Result<(tokio::runtime::Handle, Option<crate::Dial>), String> {
        match &self.dialing {
            Some((dial, runtime)) => Ok((runtime.clone(), Some(std::sync::Arc::clone(dial)))),
            None => match &*RUNTIME {
                Ok(runtime) => Ok((runtime.handle().clone(), None)),
                Err(error) => Err(error.clone()),
            },
        }
    }
}

type Sent = Box<dyn FnOnce(Result<(), String>) + Send>;

struct NativeSocket(tokio::sync::mpsc::UnboundedSender<(Vec<u8>, Sent)>);

impl Socket for NativeSocket {
    fn send(&mut self, message: Vec<u8>, done: Sent) {
        if let Err(tokio::sync::mpsc::error::SendError((_, done))) = self.0.send((message, done)) {
            done(Err("the socket closed".to_owned()));
        }
    }
}

fn pairs(headers: Vec<Header>) -> Vec<(String, String)> {
    headers
        .into_iter()
        .map(|header| (header.name, header.value))
        .collect()
}

impl Net for Native {
    fn connect(
        &self,
        url: String,
        headers: Vec<Header>,
        mut events: SocketEvents,
    ) -> Box<dyn Socket> {
        let (sending, mut outbound) = tokio::sync::mpsc::unbounded_channel::<(Vec<u8>, Sent)>();
        let (runtime, dial) = match self.runtime() {
            Ok(running) => running,
            Err(error) => {
                events(SocketEvent::Opened(Err(error)));
                return Box::new(NativeSocket(sending));
            }
        };
        runtime.spawn(async move {
            let opened = transport::native::socket(&url, &pairs(headers), dial.as_ref()).await;
            let (mut writer, mut reader) = match opened {
                Ok(opened) => opened,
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
            loop {
                tokio::select! {
                    // In a fixed order, so what the instance hears follows only from what
                    // happened: what it sent goes before what it hears.
                    biased;
                    sent = outbound.recv() => match sent {
                        Some((message, done)) => done(writer.send(message).await),
                        // Its instance let go of it: dropping the writer closes it.
                        None => return,
                    },
                    frame = reader.next() => match frame {
                        Some(Frame::Binary(message)) => events(SocketEvent::Message(message)),
                        Some(Frame::Ping(payload)) => {
                            if let Err(error) = writer.pong(payload).await {
                                events(SocketEvent::Ended(Err(error)));
                                return;
                            }
                        }
                        Some(Frame::Failed(error)) => {
                            events(SocketEvent::Ended(Err(error)));
                            return;
                        }
                        Some(Frame::Closed) | None => {
                            events(SocketEvent::Ended(Ok(())));
                            return;
                        }
                    },
                }
            }
        });
        Box::new(NativeSocket(sending))
    }

    fn fetch(&self, request: Request, done: Box<dyn FnOnce(Result<Response, Failure>) + Send>) {
        let (runtime, dial) = match self.runtime() {
            Ok(running) => running,
            Err(error) => return done(Err(Failure::Failed(error))),
        };
        runtime.spawn(async move {
            let limit = usize::try_from(request.limit).unwrap_or(usize::MAX);
            let exchanged = transport::native::exchange(
                &request.method,
                &request.url,
                &pairs(request.headers),
                &request.body,
                limit,
                dial.as_ref(),
            )
            .await;
            done(match exchanged {
                Ok((status, headers, body)) => Ok(Response {
                    status,
                    headers: headers
                        .into_iter()
                        .map(|(name, value)| Header { name, value })
                        .collect(),
                    body,
                }),
                Err(crate::http::Error::TooLarge { .. }) => Err(Failure::TooLarge),
                Err(crate::http::Error::Invalid(error)) => Err(Failure::Invalid(error)),
                Err(error) => Err(Failure::Failed(error.to_string())),
            });
        });
    }
}

#[cfg(test)]
mod tests;
