//! The native transport as the network a host serves the sandbox instances it grants `net`
//! (be3:capabilities, plans/host_as_platform_adapter.md step 5a): the same WebSockets, through
//! `HTTPS_PROXY` and trusting `tls_config`'s roots, and the same requests, as this crate's own
//! connections make. Each runs on one runtime of the process's.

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

/// The network as this process reaches it natively.
#[derive(Clone, Copy, Debug, Default)]
pub struct Native;

type Sent = Box<dyn FnOnce(Result<(), String>) + Send>;

struct NativeSocket(tokio::sync::mpsc::UnboundedSender<(Vec<u8>, Sent)>);

impl Socket for NativeSocket {
    fn send(&mut self, message: Vec<u8>, done: Sent) {
        if let Err(tokio::sync::mpsc::error::SendError((_, done))) = self.0.send((message, done)) {
            done(Err("the socket closed".to_owned()));
        }
    }
}

/// Whether `url` has `secure` as its scheme, or `plain` to a loopback host: what a granted
/// instance may reach.
fn reachable(url: &str, secure: &str, plain: &str) -> Result<(), String> {
    let Some((scheme, rest)) = url.split_once("://") else {
        return Err(format!("{url:?} is not a URL"));
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => name,
        _ => host,
    };
    let loopback = matches!(host, "localhost" | "127.0.0.1" | "[::1]");
    match scheme {
        _ if scheme.eq_ignore_ascii_case(secure) => Ok(()),
        _ if scheme.eq_ignore_ascii_case(plain) && loopback => Ok(()),
        _ => Err(format!(
            "{url} is neither {secure}: nor {plain}: to this machine"
        )),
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
        let runtime = match &*RUNTIME {
            Ok(runtime) => runtime,
            Err(error) => {
                events(SocketEvent::Opened(Err(error.clone())));
                return Box::new(NativeSocket(sending));
            }
        };
        runtime.spawn(async move {
            let opened = match reachable(&url, "wss", "ws") {
                Ok(()) => transport::native::socket(&url, &pairs(headers)).await,
                Err(error) => Err(error),
            };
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
        let runtime = match &*RUNTIME {
            Ok(runtime) => runtime,
            Err(error) => return done(Err(Failure::Failed(error.clone()))),
        };
        runtime.spawn(async move {
            if let Err(error) = reachable(&request.url, "https", "http") {
                return done(Err(Failure::Invalid(error)));
            }
            let limit = usize::try_from(request.limit).unwrap_or(usize::MAX);
            let exchanged = transport::native::exchange(
                &request.method,
                &request.url,
                &pairs(request.headers),
                &request.body,
                limit,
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
