//! The capabilities a spawner grants a sandbox instance (projects/be3/plans/host_as_platform_adapter.md, The
//! sandbox API), defined in Rust (`#[interface]`, projects/be3/plans/unified_serialization.md, Design): a guest calls
//! them through `net::guest` and `timers::guest`, and its host answers from `net::embed::Call` and
//! `timers::embed::Call` (be_wasm_host::sandbox natively), at the instance's own end of its
//! channel. Files and randomness are WASI's, a preopened directory and `random_get`.

pub use be_wasm_ops as ops;

/// The network an instance its spawner granted `net` reaches. The host answers it at the instance's own end of its channel, never through its
/// spawner. Natively any header may be sent (a proxy's credential among them); the browser sends
/// only those a page may.
#[be_wasm_ops::interface(package = "be3:capabilities")]
pub mod net {
    use be_wasm_schema::{Schema, UnknownVariant};

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Header {
        pub name: String,
        pub value: String,
    }

    /// An HTTP request (`https:`, or `http:` to a loopback host), its answer read whole.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Request {
        pub method: String,
        pub url: String,
        pub headers: Vec<Header>,
        pub body: Vec<u8>,
        /// The most bytes of the answer's body read: a longer answer fails as `TooLarge`.
        pub limit: u64,
        /// Whether a browser sends its cookies for the URL's origin with it; ignored elsewhere,
        /// where there are none.
        pub cookies: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Response {
        pub status: u16,
        pub headers: Vec<Header>,
        pub body: Vec<u8>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub enum Failure {
        /// The answer's body was longer than the request's limit.
        TooLarge,
        /// The URL or a header cannot be sent.
        Invalid(String),
        /// The server could not be reached or stopped answering.
        Failed(String),
        /// A failure a later build gave, which this one does not know.
        #[schema(unknown)]
        Other(UnknownVariant),
    }

    pub trait Net {
        async fn fetch(request: Request) -> Result<Response, Failure>;
    }

    /// A WebSocket, carrying binary messages. Dropping it closes it.
    #[resource]
    pub trait Socket {
        /// Opens a WebSocket to `url` (`wss:`, or `ws:` to a loopback host), sending `headers`
        /// with its handshake. Whether it opened is `opened`'s.
        #[constructor]
        fn new(url: String, headers: Vec<Header>);
        /// Answered once it opened, or why it could not.
        async fn opened(&self) -> Result<(), String>;
        /// Sends one binary message, answered once it is handed to the connection.
        async fn send(&self, message: Vec<u8>) -> Result<(), String>;
        /// The next binary message, none once the socket closed, or why it failed. Pings are
        /// answered by the host. Standing: a socket listens for pushes.
        #[standing]
        async fn next(&self) -> Result<Option<Vec<u8>>, String>;
    }
}

/// Sleeping, for an instance its spawner granted `timers`.
#[be_wasm_ops::interface(package = "be3:capabilities")]
pub mod timers {
    pub trait Timers {
        /// Answered once the host's monotonic clock, the one WASI's monotonic clock reads to the
        /// instance, reaches `at` nanoseconds: at once if it already has.
        #[standing]
        async fn sleep_until(at: u64);
    }
}

/// What a host implements to serve `net` to the instances it grants it (be_wasm_host's
/// capabilities natively, which answers the calls and hands this the work).
pub mod host {
    use crate::net::{Failure, Header, Request, Response};

    /// The network a host serves granted instances: be-host's natively, a test's in tests. Each call
    /// answers later, from any thread.
    pub trait Net: Send + Sync {
        /// Opens a WebSocket to `url` with `headers` sent in its handshake. `events` hears whether it
        /// opened, then each binary message, then how it ended; nothing after it ended. One that did
        /// not open need say no more: its failure to open ends it.
        fn connect(
            &self,
            url: String,
            headers: Vec<Header>,
            events: SocketEvents,
        ) -> Box<dyn Socket>;

        /// Makes an HTTP request and answers it read whole.
        fn fetch(&self, request: Request, done: Box<dyn FnOnce(Result<Response, Failure>) + Send>);
    }

    /// An open WebSocket. Dropping it closes it.
    pub trait Socket: Send {
        /// Sends a binary message, waiting for the socket to open if it has not; `done` hears once
        /// it was handed to the connection, or why not.
        fn send(&mut self, message: Vec<u8>, done: Box<dyn FnOnce(Result<(), String>) + Send>);
    }

    /// What a socket tells its instance.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum SocketEvent {
        Opened(Result<(), String>),
        Message(Vec<u8>),
        /// It closed, or failed for this reason.
        Ended(Result<(), String>),
    }

    pub type SocketEvents = Box<dyn FnMut(SocketEvent) + Send>;
}
