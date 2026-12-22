//! The displays' windows as one desktop: each window a root shows on a display shows the part of
//! one space of points its display covers, so what the root lays out there (a window it floats, a
//! view it anchors, a drag) crosses displays as it crosses the points between them. The windows
//! share one router over that space, and so one pointer, one keyboard focus and one set of
//! intercepted chords (projects/be3/decisions/the_displays_are_one_space_with_one_router.md).

use be_lib_geometry::{Rect, Vec2};
use be_lib_layers::{Affine, Layer, LayerList, WindowLayers};
use be_lib_ui_types::WindowId;
use be_lib_ui_types::input::Input;
use be_sdk_window_stack::home;

/// A window showing part of the desktop: by the root's id for it, none for its host's own, and
/// what it shows of the desktop, in its points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayWindow {
    pub window: Option<u64>,
    pub area: Rect,
}

/// The windows showing the desktop, the host's own first.
#[derive(Default)]
pub(crate) struct Desktop {
    windows: Vec<DisplayWindow>,
    /// The window the pointer was last in, and the one the keyboard was last in: one it left is
    /// heard to lose it only while no other has it, in whichever order the platform tells them.
    pointer: Option<u64>,
    keyboard: Option<u64>,
}

impl Desktop {
    pub(crate) fn show_in(&mut self, windows: Vec<DisplayWindow>) {
        self.windows = windows;
    }

    /// Whether `window` shows part of the desktop.
    pub(crate) fn shows(&self, window: Option<u64>) -> bool {
        self.origin(window).is_some()
    }

    /// Where the points of `window` start on the desktop, if it shows part of it.
    pub(crate) fn origin(&self, window: Option<u64>) -> Option<Vec2> {
        self.windows
            .iter()
            .find(|shown| shown.window == window)
            .map(|shown| shown.area.min.to_vec2())
    }

    /// Whether `input`, heard in `window` of the desktop, says something of it: one saying the
    /// pointer or the keyboard left it does not once another window of the desktop has it.
    pub(crate) fn hears(&mut self, window: Option<u64>, input: &Input) -> bool {
        match input {
            Input::Focus(false) => self.keyboard == window,
            Input::PointerLeft => self.pointer == window,
            Input::Focus(true) => {
                self.keyboard = window;
                true
            }
            Input::PointerMoved(_) | Input::PointerRested(_) | Input::PointerButton { .. } => {
                self.pointer = window;
                true
            }
            _ => true,
        }
    }

    /// Whether `layer` shows most in `window` of those showing the desktop, or nearest it: the
    /// one window describing it to a screen reader.
    pub(crate) fn describes(&self, window: Option<u64>, layer: &Layer) -> bool {
        let areas: Vec<Rect> = self.windows.iter().map(|shown| shown.area).collect();
        home(&areas, layer.bounds()).is_none_or(|at| self.windows[at].window == window)
    }

    /// `list` as its host draws it: the desktop's layers, which it names as the host's own
    /// window's, in each window showing part of them, in that window's points. The host's own is
    /// given every layer that shows in no other, so what shows nowhere is still named.
    pub(crate) fn spread(&self, list: &LayerList) -> LayerList {
        let mut windows = Vec::new();
        for held in &list.windows {
            if held.window.is_some() || self.windows.is_empty() {
                windows.push(held.clone());
                continue;
            }
            let shows = |shown: &DisplayWindow, layer: &Layer| {
                layer.shown && layer.bounds().intersect(shown.area).is_positive()
            };
            for shown in &self.windows {
                let own = shown.window.is_none();
                windows.push(WindowLayers {
                    window: shown.window.map(WindowId::from_raw),
                    layers: held
                        .layers
                        .iter()
                        .filter(|layer| {
                            shows(shown, layer)
                                || own && !self.windows.iter().any(|other| shows(other, layer))
                        })
                        .map(|layer| Layer {
                            transform: Affine {
                                x: layer.transform.x - shown.area.min.x,
                                y: layer.transform.y - shown.area.min.y,
                                ..layer.transform
                            },
                            ..layer.clone()
                        })
                        .collect(),
                });
            }
        }
        LayerList { windows }
    }
}

#[cfg(test)]
mod tests;
