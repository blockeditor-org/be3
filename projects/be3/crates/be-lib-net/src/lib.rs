//! The network as a host reaches it natively: WebSockets and HTTP requests to any URL, through
//! `HTTPS_PROXY` and trusting `tls_config`'s roots, or over connections a `Dial` makes (a server in
//! process). be-block-client's connections run on it, and so does the network a host serves the
//! sandbox instances it grants `net` (be3:capabilities, `Native`). Only the error a request
//! fails with (`http::Error`) is there on every target.

pub mod http;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
mod socket;

#[cfg(not(target_arch = "wasm32"))]
pub use native::Native;
#[cfg(not(target_arch = "wasm32"))]
pub use socket::*;
