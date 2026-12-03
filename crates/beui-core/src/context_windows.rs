//! A context's windows: the main one's state and requests, the others it knows and shows, the
//! one it draws into, which takes the keyboard, its layers' spaces and escaped layers, and what
//! the person asked of a window (fullscreen, close, raise).

use std::cell::{Cell, RefCell};

use beui_types::geometry::Region;
use beui_types::layer::{HostTransform, LayerSpace};
use beui_types::{HostPlacement, Pos2, Vec2, WindowId, WindowReport, WindowRequest};

use crate::context::{EscapedOutput, Moved};
use crate::display::Layer;
use crate::window::{Appearance, WindowHosting, WindowState};

#[derive(Clone, Default)]
pub(crate) struct KnownWindow {
    pub(crate) size: Option<Vec2>,
    pub(crate) placement: Option<HostPlacement>,
    pub(crate) pixels_per_point: Option<f32>,
    pub(crate) origin: Option<Pos2>,
}

pub(crate) struct ShownWindow {
    pub(crate) id: WindowId,
    pub(crate) size: Vec2,
    pub(crate) layers: Vec<Layer>,
    pub(crate) damage: Region,
    pub(crate) moved: Option<Moved>,
    pub(crate) title: Option<String>,
    pub(crate) notice: Option<String>,
    pub(crate) appearance: Option<Appearance>,
}

pub(crate) struct ContextWindows {
    pub(crate) window: RefCell<WindowState>,
    pub(crate) window_requests: RefCell<Vec<WindowRequest>>,
    pub(crate) known: RefCell<be_lib_stable_hash::HashMap<WindowId, KnownWindow>>,
    pub(crate) window_reports: RefCell<Vec<WindowReport>>,
    pub(crate) shown_windows: RefCell<Vec<ShownWindow>>,
    pub(crate) drawing_into: Cell<WindowId>,
    pub(crate) keyboard_window: Cell<WindowId>,
    pub(crate) every_sample: RefCell<Vec<WindowId>>,
    pub(crate) window_hosting: Cell<WindowHosting>,
    pub(crate) shows_main: Cell<bool>,
    pub(crate) hosts_scrims: Cell<bool>,
    pub(crate) layer_spaces: RefCell<be_lib_stable_hash::HashMap<WindowId, LayerSpace>>,
    pub(crate) layer_dismissals: RefCell<Vec<u64>>,
    pub(crate) escaped: RefCell<Vec<EscapedOutput>>,
    pub(crate) escaped_targets: RefCell<Vec<(u64, WindowId, HostTransform)>>,
    pub(crate) keyboard_in_a_window: Cell<bool>,
    pub(crate) fullscreen: Cell<Option<bool>>,
    pub(crate) fullscreen_shown: Cell<bool>,
    pub(crate) close_requested: Cell<bool>,
    pub(crate) raise_requested: Cell<bool>,
}

impl ContextWindows {
    pub(crate) fn new() -> Self {
        Self {
            window: RefCell::new(WindowState::default()),
            window_requests: RefCell::new(Vec::new()),
            known: RefCell::new(be_lib_stable_hash::HashMap::default()),
            window_reports: RefCell::new(Vec::new()),
            shown_windows: RefCell::new(Vec::new()),
            drawing_into: Cell::new(WindowId::MAIN),
            keyboard_window: Cell::new(WindowId::MAIN),
            every_sample: RefCell::new(Vec::new()),
            window_hosting: Cell::new(WindowHosting::None),
            shows_main: Cell::new(true),
            hosts_scrims: Cell::new(false),
            layer_spaces: RefCell::new(be_lib_stable_hash::HashMap::default()),
            layer_dismissals: RefCell::new(Vec::new()),
            escaped: RefCell::new(Vec::new()),
            escaped_targets: RefCell::new(Vec::new()),
            keyboard_in_a_window: Cell::new(false),
            fullscreen: Cell::new(None),
            fullscreen_shown: Cell::new(false),
            close_requested: Cell::new(false),
            raise_requested: Cell::new(false),
        }
    }
}
