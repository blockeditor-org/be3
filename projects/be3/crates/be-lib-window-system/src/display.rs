//! The displays a platform shows its windows on, where it has several (beui-platform-drm, the
//! dummy platform with displays): handed to the app through `Setup`.

use std::cell::RefCell;
use std::rc::Rc;

use be_lib_geometry::{Pos2, Rect, Vec2};
use be_lib_ui_types::window::{HostPlacement, WindowPlacement};

#[derive(Clone, Debug, PartialEq)]
/// A display on the desktop. `id` is stable while the monitor stays plugged in;
/// `position` and `size` are in the desktop's points, `size` being the physical
/// mode over `scale`.
pub struct Display {
    pub id: String,
    pub name: String,
    pub position: Pos2,
    pub size: Vec2,
    pub scale: f32,
}

impl Display {
    pub fn rect(&self) -> Rect {
        Rect::from_min_size(self.position, self.size)
    }
}

#[derive(Default)]
struct Shared {
    displays: RefCell<Vec<Display>>,
    watchers: RefCell<Vec<Rc<dyn Fn()>>>,
}

#[derive(Clone, Default)]
/// The displays on the desktop, handed to the app through `Setup`, the one the main window is on
/// first. The app opens a window on each other at `placement(id)` and the display's size; one
/// placed nowhere else is an overlay in the window it was opened in. Mirrors and displays turned
/// off are not listed.
pub struct Displays(Rc<Shared>);

impl Displays {
    pub fn new(displays: Vec<Display>) -> Self {
        let handle = Self::default();
        handle.set(displays);
        handle
    }

    pub fn displays(&self) -> Vec<Display> {
        self.0.displays.borrow().clone()
    }

    pub fn display(&self, id: &str) -> Option<Display> {
        self.0
            .displays
            .borrow()
            .iter()
            .find(|display| display.id == id)
            .cloned()
    }

    /// Hears every change (plugged, unplugged, a new mode, rotation or scale) before
    /// the frame it reaches lays out.
    pub fn watch(&self, watcher: impl Fn() + 'static) {
        self.0.watchers.borrow_mut().push(Rc::new(watcher));
    }

    pub fn placement(&self, id: &str) -> WindowPlacement {
        WindowPlacement::Host(Self::placement_of(id))
    }

    /// The place the window filling the display `id` opens at, by itself.
    pub fn placement_of(id: &str) -> HostPlacement {
        HostPlacement(format!("drm display {id}"))
    }

    pub fn placed(&self, placement: &HostPlacement) -> Option<String> {
        self.0
            .displays
            .borrow()
            .iter()
            .find(|display| Self::placement_of(&display.id) == *placement)
            .map(|display| display.id.clone())
    }

    pub fn set(&self, displays: Vec<Display>) {
        if *self.0.displays.borrow() == displays {
            return;
        }
        *self.0.displays.borrow_mut() = displays;
        let watchers = self.0.watchers.borrow().clone();
        for watcher in watchers {
            watcher();
        }
    }
}
