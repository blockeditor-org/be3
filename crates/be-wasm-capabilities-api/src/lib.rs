//! The capabilities a spawner grants a sandbox instance (plans/host_as_platform_adapter.md, step
//! 5a): the WIT world `be3:capabilities/granted` and the Rust generated from it, which a guest
//! calls through `guest::net` and `guest::timers` and its host answers from `embed::net::Call` and
//! `embed::timers::Call` (be_wasm_host::sandbox natively), at the instance's own end of its
//! channel. Files and randomness are WASI's, a preopened directory and `random_get`.

pub use be_wasm_ops as ops;

be_wasm_ops_bindgen::generate!({
    path: "wit",
    world: "granted",
    deps: ["../be-wasm-ops/wit"],
});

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
