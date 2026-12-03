//! What a context simulates for development and tests: touch with the mouse, an input
//! simulation (the inspector's drawn mouse and keyboard), and another screen's size and density.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use beui_types::{CursorIcon, Event, Rect};

use crate::painter::Painter;
use crate::screen_simulation::ScreenSimulation;

pub trait InputSimulation: Any {
    fn enabled(&self) -> bool;

    fn set_enabled(&mut self, enabled: bool);

    fn translate(&mut self, events: Vec<Event>, now: Instant) -> (Vec<Event>, Option<Duration>);

    fn measure(&mut self, viewport: Rect, scale: f32);

    fn reserved(&self) -> f32;

    fn keyboard(&mut self, _shown: Option<Rect>) {}

    fn take_keyboard_toggle(&mut self) -> bool {
        false
    }

    fn painting(&self) -> bool;

    fn paint(&mut self, painter: &Painter, icon: CursorIcon) -> Rect;

    fn as_any(&self) -> &dyn Any;

    fn as_any_mut(&mut self) -> &mut dyn Any;
}

pub(crate) struct Simulation {
    pub(crate) touch_emulation: Cell<bool>,
    pub(crate) input_simulation: RefCell<Option<Box<dyn InputSimulation>>>,
    pub(crate) simulation_area: Cell<(Rect, f32)>,
    pub(crate) mouse_viewport: Cell<Option<Rect>>,
    pub(crate) simulated_pixels_per_point: Cell<Option<f32>>,
    pub(crate) screen_simulation: Cell<Option<ScreenSimulation>>,
    pub(crate) screen_scale: Cell<f32>,
}

impl Simulation {
    pub(crate) fn new() -> Self {
        Self {
            touch_emulation: Cell::new(false),
            input_simulation: RefCell::new(None),
            simulation_area: Cell::new((Rect::NOTHING, 1.0)),
            mouse_viewport: Cell::new(None),
            simulated_pixels_per_point: Cell::new(None),
            screen_simulation: Cell::new(None),
            screen_scale: Cell::new(1.0),
        }
    }
}
