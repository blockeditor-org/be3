//! Where the accept loop (`serve_with_mail`) takes its connections from: a TCP listener, as a
//! deployed server does, or streams in memory ([`memory`]), as a test that runs the server in
//! its own process does (plans/a_deterministic_test_host.md, The server inside). Either way each
//! connection is served the same, by `http::serve`.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
};

use tokio::{
    io::{AsyncRead, AsyncWrite, DuplexStream},
    net::{TcpListener, TcpStream},
    sync::mpsc,
};

/// A source of connections.
pub trait Listener: Send + 'static {
    type Stream: AsyncRead + AsyncWrite + Unpin + Send + 'static;

    /// The next connection, and its peer's address when it has one: a stream in memory has
    /// none, and counts as the loopback address it stands in for.
    fn accept(
        &mut self,
    ) -> impl Future<Output = io::Result<(Self::Stream, Option<SocketAddr>)>> + Send;

    /// The URL clients reach it at, when the server's config names none
    /// (`ServerConfig::public_url`).
    fn url(&self) -> io::Result<String>;
}

impl Listener for TcpListener {
    type Stream = TcpStream;

    async fn accept(&mut self) -> io::Result<(TcpStream, Option<SocketAddr>)> {
        let (stream, peer) = TcpListener::accept(self).await?;
        let _ = stream.set_nodelay(true);
        Ok((stream, Some(peer)))
    }

    /// The address it listens on, as loopback when it listens on every address.
    fn url(&self) -> io::Result<String> {
        let mut address = self.local_addr()?;
        if address.ip().is_unspecified() {
            address.set_ip(match address {
                SocketAddr::V4(_) => IpAddr::V4(Ipv4Addr::LOCALHOST),
                SocketAddr::V6(_) => IpAddr::V6(Ipv6Addr::LOCALHOST),
            });
        }
        Ok(format!("http://{address}/"))
    }
}

/// The address a connection with no peer address (one in memory) counts as.
pub(crate) const IN_PROCESS: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// How many bytes each direction of a stream in memory holds before its writer waits.
const MEMORY_BUFFER: usize = 64 * 1024;

/// Connections in memory to a server reached at `url`: the [`Dialer`] a client connects with,
/// and the [`Memory`] listener the server accepts from.
pub fn memory(url: impl Into<String>) -> (Dialer, Memory) {
    let (sender, receiver) = mpsc::unbounded_channel();
    (
        Dialer(sender),
        Memory {
            incoming: receiver,
            url: url.into(),
        },
    )
}

/// Connects to a [`Memory`] listener. Clones dial the same server.
#[derive(Clone)]
pub struct Dialer(mpsc::UnboundedSender<DuplexStream>);

impl Dialer {
    /// A new connection, the client's end of it; None once the server stopped listening.
    pub fn connect(&self) -> Option<DuplexStream> {
        let (client, server) = tokio::io::duplex(MEMORY_BUFFER);
        self.0.send(server).ok()?;
        Some(client)
    }
}

/// Connections a [`Dialer`] makes, accepted in the order it made them.
pub struct Memory {
    incoming: mpsc::UnboundedReceiver<DuplexStream>,
    url: String,
}

impl Listener for Memory {
    type Stream = DuplexStream;

    async fn accept(&mut self) -> io::Result<(DuplexStream, Option<SocketAddr>)> {
        match self.incoming.recv().await {
            Some(stream) => Ok((stream, None)),
            // Every dialer went: no connection comes again, as a listener that never accepts.
            None => std::future::pending().await,
        }
    }

    fn url(&self) -> io::Result<String> {
        Ok(self.url.clone())
    }
}
