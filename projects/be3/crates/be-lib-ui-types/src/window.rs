use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

pub use crate::types::{
    ImeArea, TabEnd, WindowEdge, WindowLevel, WindowPlacement, WindowReport, WindowRequest,
    WindowRequests, WindowRole,
};

impl ImeArea {
    /// The area as bytes, as a root guest hands its host the input method's area (be3:root's
    /// `frame-done`, projects/be3/crates/be-wasm-root-api), which `decode` reads back.
    pub fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("an input method's area always serializes")
    }

    /// The area `encode` wrote.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        be_wasm_schema::decode(bytes)
            .map_err(|error| format!("the input method's area could not be read: {error}"))
    }

    pub fn translated(self, by: be_lib_geometry::Vec2) -> Self {
        Self {
            rect: self.rect.translate(by),
            cursor: self.cursor.translate(by),
            ..self
        }
    }
}

#[derive(
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Debug,
    Default,
    Serialize,
    Deserialize,
    be_wasm_schema::Schema,
)]
#[serde(transparent)]
#[schema(unfrozen)]
pub struct WindowId(u64);

static NEXT_WINDOW: AtomicU64 = AtomicU64::new(1);

impl WindowId {
    pub const MAIN: Self = Self(0);
    /// No window: where a carry is while it is outside every window of its program.
    pub const NOWHERE: Self = Self(u64::MAX);

    pub fn next() -> Self {
        Self(NEXT_WINDOW.fetch_add(1, Ordering::Relaxed))
    }

    pub fn is_main(self) -> bool {
        self == Self::MAIN
    }

    pub fn raw(self) -> u64 {
        self.0
    }

    /// The window `raw` names, as a root guest and its host name windows by number (be3:root's
    /// `frame-request.windows` and `input.deliver`).
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, be_wasm_schema::Schema)]
#[serde(transparent)]
#[schema(unfrozen)]
pub struct HostPlacement(pub String);

/// `items` as bytes, as a root guest and its host hand each other window requests and reports
/// (be3:root's `frame-done.window-requests` and `frame-request.reports`), which `decode_all`
/// reads back.
fn encode_all<T: be_wasm_schema::Encode>(items: &[T]) -> Vec<u8> {
    match items {
        [] => Vec::new(),
        items => be_wasm_schema::encode(items).expect("windows' requests and reports serialize"),
    }
}

/// What `encode_all` wrote; none for no bytes.
fn decode_all<T: for<'de> be_wasm_schema::Decode<'de>>(
    bytes: &[u8],
    what: &str,
) -> Result<Vec<T>, String> {
    match bytes {
        [] => Ok(Vec::new()),
        bytes => be_wasm_schema::decode(bytes)
            .map_err(|error| format!("the windows' {what} could not be read: {error}")),
    }
}

impl WindowRequest {
    /// `requests` as bytes, which `decode_all` reads back: none as no bytes.
    pub fn encode_all(requests: &[Self]) -> Vec<u8> {
        encode_all(requests)
    }

    pub fn decode_all(bytes: &[u8]) -> Result<Vec<Self>, String> {
        decode_all(bytes, "requests")
    }

    pub fn window(&self) -> WindowId {
        match self {
            Self::Open { window, .. }
            | Self::BeginResize { window, .. }
            | Self::Resize { window, .. }
            | Self::Place { window, .. } => *window,
            Self::BeginMove(window) | Self::Raise(window) | Self::Close(window) => *window,
        }
    }
}

impl WindowReport {
    /// `reports` as bytes, which `decode_all` reads back: none as no bytes.
    pub fn encode_all(reports: &[Self]) -> Vec<u8> {
        encode_all(reports)
    }

    pub fn decode_all(bytes: &[u8]) -> Result<Vec<Self>, String> {
        decode_all(bytes, "reports")
    }

    pub fn window(&self) -> WindowId {
        match self {
            Self::Resized { window, .. }
            | Self::Placed { window, .. }
            | Self::Rastered { window, .. }
            | Self::Moved { window, .. }
            | Self::Focused { window, .. } => *window,
            Self::Closed(window) => *window,
        }
    }
}

#[cfg(test)]
mod tests;
