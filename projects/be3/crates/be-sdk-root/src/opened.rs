//! The windows a root opens beside its host's own (projects/be3/plans/host_as_platform_adapter.md,
//! step 23): it asks with be-lib-ui-types' `WindowRequest`s (be3:root's
//! `frame-done.window-requests`), draws each in its layer list under the id it chose, and hears
//! what came of them in its next frame (`frame-request.windows` and `reports`).

use std::collections::BTreeMap;

use be_lib_geometry::Vec2;
use be_lib_ui_types::window::{
    WindowId, WindowLevel, WindowPlacement, WindowReport, WindowRequest, WindowRole,
};
use be_wasm_root_api::{FrameRequest, WindowSize};

/// The windows the root has open, as their host last showed them, and what it asked of them
/// since its last frame.
#[derive(Default)]
pub struct OpenedWindows {
    /// Each window asked open and not yet closed, with its size once the host showed it.
    open: BTreeMap<WindowId, Option<WindowSize>>,
    asked: Vec<WindowRequest>,
}

impl OpenedWindows {
    /// Asks its host to open `window`, `size` points across, where the pointer is. An id the
    /// root holds open already, or the host's own, the host closes again.
    pub fn open(&mut self, window: WindowId, size: Vec2) {
        self.open.insert(window, None);
        self.asked.push(WindowRequest::Open {
            window,
            placement: WindowPlacement::AtPointer,
            size,
            role: WindowRole::Normal,
            level: WindowLevel::Normal,
        });
    }

    /// Asks its host to open `window`, `size` points across, offscreen
    /// (`WindowPlacement::Offscreen`): its host draws it into a texture, which a layer of
    /// another of its windows shows (be-lib-layers' `Surface::Offscreen`).
    pub fn open_offscreen(&mut self, window: WindowId, size: Vec2) {
        self.open.insert(window, None);
        self.asked.push(WindowRequest::Open {
            window,
            placement: WindowPlacement::Offscreen,
            size,
            role: WindowRole::Normal,
            level: WindowLevel::Normal,
        });
    }

    /// Asks its host to close `window`, which it no longer draws.
    pub fn close(&mut self, window: WindowId) {
        if self.open.remove(&window).is_some() {
            self.asked.push(WindowRequest::Close(window));
        }
    }

    pub fn is_open(&self, window: WindowId) -> bool {
        self.open.contains_key(&window)
    }

    /// `window` as its host shows it this frame, once it shows it.
    pub fn size(&self, window: WindowId) -> Option<WindowSize> {
        self.open.get(&window).copied().flatten()
    }

    /// Takes in what `request` says of its windows: the size each open one is shown at, and
    /// those the host closed, or would not open, which it answers. Says what could not be read.
    pub fn heard(&mut self, request: &FrameRequest) -> Result<Vec<WindowId>, String> {
        let mut closed = Vec::new();
        for report in WindowReport::decode_all(&request.reports)? {
            if let WindowReport::Closed(window) = report {
                self.open.remove(&window);
                closed.push(window);
            }
        }
        for shown in &request.windows {
            if let Some(window) = shown.window.map(WindowId::from_raw)
                && let Some(size) = self.open.get_mut(&window)
            {
                *size = Some(shown.size);
            }
        }
        Ok(closed)
    }

    /// What it asked of its windows since the last call, for `frame-done.window-requests`.
    pub fn take_requests(&mut self) -> Vec<u8> {
        WindowRequest::encode_all(&std::mem::take(&mut self.asked))
    }
}

#[cfg(test)]
mod tests;
