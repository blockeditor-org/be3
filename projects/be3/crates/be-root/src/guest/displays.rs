//! The displays its host shows windows on (`frame-request.displays`): the host's own window is
//! on the first, and the root opens one on each of the others, so together they show one desktop
//! (`be_sdk_root::DisplayWindow`), whose points start at the host's window's top left.

use be_lib_geometry::{Pos2, Rect, pos2, vec2};
use be_lib_ui_types::window::{HostPlacement, WindowId, WindowPlacement};
use be_sdk_api::Insets;
use be_sdk_root::{DisplayWindow, OpenedWindows};
use be_wasm_root_api::FrameRequest;

use super::Window;

/// A window of the root's its host shows this frame, which shows one display's part of the
/// desktop.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct DisplayShown {
    /// The window by the root's id for it, none for its host's own.
    pub(super) window: Option<u64>,
    /// The display it is on, counted from the one the host's own window is on.
    pub(super) display: u32,
    /// The monitor it is (`Display::id`), empty where its host tells no displays.
    pub(super) id: String,
    /// Where it starts on the desktop.
    pub(super) at: Pos2,
    pub(super) size: Window,
}

impl DisplayShown {
    /// The host's own window, `size` large.
    pub(super) fn main(size: Window) -> Self {
        Self {
            window: None,
            display: 0,
            id: String::new(),
            at: Pos2::ZERO,
            size,
        }
    }

    /// What it shows of the desktop.
    pub(super) fn area(&self) -> Rect {
        self.size.rect().translate(self.at.to_vec2())
    }

    /// What of that is clear of what covers the window's edges: where the session shows.
    pub(super) fn clear(&self) -> Rect {
        self.size.clear().translate(self.at.to_vec2())
    }

    /// What covers the window's edges, around what is clear.
    pub(super) fn covered(&self) -> Insets {
        Insets::between(self.area(), self.clear())
    }
}

/// The windows the root opened on its host's displays.
#[derive(Default)]
pub(super) struct Displays {
    opened: OpenedWindows,
    /// The window asked open on each display but the first, by the display's placement: kept
    /// while the display is there, so one its host closed or would not open is not asked again.
    windows: Vec<(String, WindowId)>,
    /// Where the first display, which the root's own desktop starts at, is on its host's.
    origin: Pos2,
}

impl Displays {
    pub(super) fn origin(&self) -> beui::Vec2 {
        self.origin.to_vec2()
    }

    /// Opens a window on each display that has none and closes those of the displays that went,
    /// and answers those `request` shows, the host's own first.
    pub(super) fn follow(&mut self, request: &FrameRequest) -> Vec<DisplayShown> {
        self.opened
            .heard(request)
            .expect("the root's host hands it be-lib-ui-types' window reports, encoded");
        let further = request.displays.get(1..).unwrap_or_default();
        let opened = &mut self.opened;
        self.windows.retain(|(placement, window)| {
            let there = further
                .iter()
                .any(|display| display.placement == *placement);
            if !there {
                opened.close(*window);
            }
            there
        });
        for display in further {
            let held = self
                .windows
                .iter()
                .any(|(placement, _)| *placement == display.placement);
            if !held {
                let window = WindowId::next();
                self.opened.open(
                    window,
                    WindowPlacement::Host(HostPlacement(display.placement.clone())),
                    vec2(display.size.width, display.size.height),
                );
                self.windows.push((display.placement.clone(), window));
            }
        }
        let main = request
            .windows
            .iter()
            .find(|shown| shown.window.is_none())
            .map_or_else(Window::default, Window::of);
        let origin = request
            .displays
            .first()
            .map_or(Pos2::ZERO, |display| pos2(display.x, display.y));
        self.origin = origin;
        let shown = (1..).zip(further).filter_map(|(at, display)| {
            let (_, window) = self
                .windows
                .iter()
                .find(|(placement, _)| *placement == display.placement)?;
            Some(DisplayShown {
                window: Some(window.raw()),
                display: at,
                id: display.id.clone(),
                at: pos2(display.x - origin.x, display.y - origin.y),
                size: Window::of(&self.opened.shown(*window)?),
            })
        });
        let first = DisplayShown {
            id: request
                .displays
                .first()
                .map_or_else(String::new, |display| display.id.clone()),
            ..DisplayShown::main(main)
        };
        std::iter::once(first).chain(shown).collect()
    }

    /// What it asked of its windows since the last call (`frame-done.window-requests`).
    pub(super) fn take_requests(&mut self) -> Vec<u8> {
        self.opened.take_requests()
    }
}

/// `shown` as the desktop's windows (`Embedding::show_in`).
pub(super) fn desktop_windows(shown: &[DisplayShown]) -> Vec<DisplayWindow> {
    shown
        .iter()
        .map(|shown| DisplayWindow {
            window: shown.window,
            area: shown.area(),
        })
        .collect()
}
