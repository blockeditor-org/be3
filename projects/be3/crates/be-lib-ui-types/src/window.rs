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
        postcard::to_allocvec(self).expect("an input method's area always serializes")
    }

    /// The area `encode` wrote.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        postcard::from_bytes(bytes)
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

    pub fn next() -> Self {
        Self(NEXT_WINDOW.fetch_add(1, Ordering::Relaxed))
    }

    pub fn is_main(self) -> bool {
        self == Self::MAIN
    }

    pub fn raw(self) -> u64 {
        self.0
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, be_wasm_schema::Schema)]
#[serde(transparent)]
#[schema(unfrozen)]
pub struct HostPlacement(pub String);

impl WindowRequest {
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
