use std::cell::{Cell, RefCell};
use std::rc::Rc;

use be_lib_geometry::Pos2;
use be_lib_window_system::app::Waker;

use crate::rotation::Rotation;

pub use be_lib_ui_types::{DisplayConfig, DisplayMode, DisplaySetup, DisplayUse};

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub id: String,
    pub name: String,
    pub connector: String,
    pub modes: Vec<DisplayMode>,
    pub default: DisplayMode,
    pub preferred: DisplayMode,
    pub current: DisplayMode,
    pub rotation: Rotation,
    pub default_scale: f32,
}

/// The scale chosen for `display`: none leaves it to `density.rs`'s guess from its
/// physical size.
pub(crate) fn chosen_scale(display: &DisplaySetup) -> Option<f32> {
    display
        .scale
        .filter(|scale| scale.is_finite() && *scale > 0.0)
}

/// Where `display` is placed on the desktop (`layout::arrange`): kept while it shares an edge
/// with a display placed before it and overlaps none, else moved to the nearest place that does;
/// one placed nowhere goes right of the rest.
pub(crate) fn chosen_place(display: &DisplaySetup) -> Option<Pos2> {
    display
        .position
        .filter(|place| place.x.is_finite() && place.y.is_finite())
}

/// Whether two configurations put the displays in the same places, for the same uses.
pub(crate) fn same_arrangement(one: &DisplayConfig, other: &DisplayConfig) -> bool {
    let arrangement = |config: &DisplayConfig| {
        config
            .displays
            .iter()
            .map(|display| (display.id.clone(), display.used.clone(), display.position))
            .collect::<Vec<_>>()
    };
    one.main == other.main && arrangement(one) == arrangement(other)
}

type MonitorsListener = Rc<dyn Fn(&[Monitor])>;

#[derive(Clone)]
pub struct DisplayControl {
    pending: Rc<RefCell<Option<DisplayConfig>>>,
    zoom: Rc<Cell<f32>>,
    blanked: Rc<Cell<Option<bool>>>,
    woken: Rc<Cell<bool>>,
    monitors: Rc<RefCell<Vec<Monitor>>>,
    listener: Rc<RefCell<Option<MonitorsListener>>>,
    waker: Waker,
}

impl DisplayControl {
    pub(crate) fn new(waker: Waker) -> Self {
        Self {
            pending: Rc::default(),
            zoom: Rc::new(Cell::new(1.0)),
            blanked: Rc::default(),
            woken: Rc::default(),
            monitors: Rc::default(),
            listener: Rc::default(),
            waker,
        }
    }

    pub fn set(&self, config: DisplayConfig) {
        *self.pending.borrow_mut() = Some(config);
        self.waker.wake();
    }

    /// Has every display scaled `zoom` times its own scale (`DisplaySetup::scale`), so each holds
    /// as many fewer points.
    pub fn set_zoom(&self, zoom: f32) {
        self.zoom.set(zoom);
        self.waker.wake();
    }

    pub(crate) fn zoom(&self) -> f32 {
        self.zoom.get()
    }

    pub fn set_blanked(&self, blanked: bool) {
        self.blanked.set(Some(blanked));
        self.waker.wake();
    }

    pub(crate) fn take_blanked(&self) -> Option<bool> {
        self.blanked.take()
    }

    pub fn take_woken(&self) -> bool {
        self.woken.take()
    }

    pub(crate) fn woke(&self) {
        self.woken.set(true);
    }

    pub fn on_monitors(&self, listener: impl Fn(&[Monitor]) + 'static) {
        let monitors = self.monitors.borrow().clone();
        listener(&monitors);
        *self.listener.borrow_mut() = Some(Rc::new(listener));
    }

    pub(crate) fn take(&self) -> Option<DisplayConfig> {
        self.pending.borrow_mut().take()
    }

    pub(crate) fn set_monitors(&self, monitors: Vec<Monitor>) {
        if *self.monitors.borrow() == monitors {
            return;
        }
        *self.monitors.borrow_mut() = monitors.clone();
        let listener = self.listener.borrow().clone();
        if let Some(listener) = listener {
            listener(&monitors);
        }
    }
}
