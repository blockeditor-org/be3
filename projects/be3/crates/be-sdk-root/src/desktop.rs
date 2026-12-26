//! The displays' windows as one desktop: each window a root shows on a display shows the part of
//! one space of points its display covers, so what the root lays out there (a window it floats, a
//! view it anchors, a drag) crosses displays as it crosses the points between them. The windows
//! share one router over that space, and so one pointer, one keyboard focus and one set of
//! intercepted chords (projects/be3/decisions/the_displays_are_one_space_with_one_router.md).

use std::collections::BTreeMap;

use be_lib_geometry::{Rect, Vec2};
use be_lib_layers::{Affine, Layer, LayerList, Surface, WindowLayers};
use be_lib_ui_types::WindowId;
use be_lib_ui_types::input::Input;
use be_sdk_window_stack::home;

use crate::changes::changed;

/// A window showing part of the desktop: by the root's id for it, none for its host's own, and
/// what it shows of the desktop, in its points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayWindow {
    pub window: Option<u64>,
    pub area: Rect,
}

/// What one window shows of a surface of the root's own that is over the whole desktop: a surface
/// of its own, at the window's scale. The layers name the whole, which is not drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub window: Option<u64>,
    pub surface: u32,
    pub size: (u32, u32),
    /// What it shows of the whole, in its pixels.
    pub area: Rect,
}

/// The windows showing the desktop, the host's own first.
#[derive(Default)]
pub(crate) struct Desktop {
    windows: Vec<DisplayWindow>,
    /// The pieces of each of the root's surfaces drawn in pieces.
    pieces: BTreeMap<u32, Vec<Piece>>,
    /// The window the pointer was last in: one it left is heard to lose it only while no other
    /// has it.
    pointer: Option<u64>,
}

impl Desktop {
    pub(crate) fn show_in(&mut self, windows: Vec<DisplayWindow>) {
        if self.windows != windows {
            self.windows = windows;
            changed();
        }
    }

    pub(crate) fn show_pieces(&mut self, whole: u32, pieces: Vec<Piece>) {
        if self.pieces(Surface::Root(whole)) == pieces {
            return;
        }
        match pieces.is_empty() {
            true => _ = self.pieces.remove(&whole),
            false => _ = self.pieces.insert(whole, pieces),
        }
        changed();
    }

    pub(crate) fn pieces(&self, surface: Surface) -> &[Piece] {
        let whole = match surface {
            Surface::Root(whole) => self.pieces.get(&whole),
            _ => None,
        };
        whole.map_or(&[], Vec::as_slice)
    }

    /// `layer` as `window` shows it: by its piece, where its surface is drawn in pieces.
    pub(crate) fn pieced(&self, window: Option<u64>, layer: &Layer) -> Layer {
        let mut pieces = self.pieces(layer.surface).iter();
        let Some(piece) = pieces.find(|piece| piece.window == window) else {
            return layer.clone();
        };
        let (width, height) = piece.size;
        let to_whole = Affine {
            xx: piece.area.width() / width as f32,
            yy: piece.area.height() / height as f32,
            x: piece.area.min.x,
            y: piece.area.min.y,
            ..Affine::IDENTITY
        };
        layer.shown_by(Surface::Root(piece.surface), piece.size, &to_whole)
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
    /// pointer left it does not once another window of the desktop has it.
    pub(crate) fn hears(&mut self, window: Option<u64>, input: &Input) -> bool {
        match input {
            Input::PointerLeft => self.pointer == window,
            Input::PointerMoved(_) | Input::PointerRested(_) | Input::PointerButton { .. } => {
                self.pointer = window;
                true
            }
            _ => true,
        }
    }

    /// Whether `layer` shows most in `window` of those showing the desktop, or nearest it: the
    /// one window describing it to a screen reader, but for one drawn in pieces, each described
    /// where it is.
    pub(crate) fn describes(&self, window: Option<u64>, layer: &Layer) -> bool {
        let pieces = self.pieces(layer.surface);
        if !pieces.is_empty() {
            return pieces.iter().any(|piece| piece.window == window);
        }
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
                        .map(|layer| {
                            let mut layer = self.pieced(shown.window, layer);
                            layer.transform.x -= shown.area.min.x;
                            layer.transform.y -= shown.area.min.y;
                            layer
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
