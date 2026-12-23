//! The requests an app's fetches make (`network`).

/// A request an app sends (`send`): any method, its headers in order, and its body, empty
/// for none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// A response's status and headers, whatever the status, and the URL it came from after
/// any redirects, which the caller checks as it checked the request's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Head {
    pub url: String,
    pub status: u16,
    pub headers: Vec<(String, String)>,
}

/// What `send` delivers, in order: `Head` or `Failed` first; after `Head`, the body's chunks
/// and then `Done`, or `Failed` if the rest did not arrive. Nothing comes after an abort.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    be_guest,
    expect(dead_code, reason = "a guest's `send` only fails so far (`guest`)")
)]
pub enum Event {
    Head(Head),
    Chunk(Vec<u8>),
    Done,
    Failed(String),
}

/// The most body chunks `send` reads ahead of what its caller passed on (`Flow::release`),
/// so a slow reader holds the download back instead of the host holding the body.
#[cfg(not(target_arch = "wasm32"))]
pub const CHUNKS_AHEAD: usize = 4;

// A guest sends no request of this kind: its block stack reaches the network through its own
// transport (be-block-client's), and is handed the apps it knows rather than fetching them, so
// what its editors ask to send fails (`guest`).
#[cfg(be_guest)]
mod guest;
#[cfg(not(target_arch = "wasm32"))]
mod native;

#[cfg(be_guest)]
pub use guest::{Flow, send};
#[cfg(not(target_arch = "wasm32"))]
pub use native::{Flow, send};
