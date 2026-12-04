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

/// What a context simulates for development and tests (`Context::simulation`).
pub(crate) struct SimulationState {
    pub(crate) touch_emulation: Cell<bool>,
    pub(crate) input_simulation: RefCell<Option<Box<dyn InputSimulation>>>,
    pub(crate) simulation_area: Cell<(Rect, f32)>,
    pub(crate) mouse_viewport: Cell<Option<Rect>>,
    pub(crate) simulated_pixels_per_point: Cell<Option<f32>>,
    pub(crate) screen_simulation: Cell<Option<ScreenSimulation>>,
    pub(crate) screen_scale: Cell<f32>,
}

impl SimulationState {
    pub(crate) fn touch_emulation(&self) -> bool {
        self.touch_emulation.get()
    }

    pub(crate) fn set_touch_emulation(&self, enabled: bool) {
        self.touch_emulation.set(enabled);
    }

    pub(crate) fn mouse_enabled(&self) -> bool {
        self.input_simulation
            .borrow()
            .as_ref()
            .is_some_and(|simulation| simulation.enabled())
    }

    pub(crate) fn set_input(&self, mut simulation: Box<dyn InputSimulation>) {
        let (viewport, scale) = self.simulation_area.get();
        simulation.measure(viewport, scale);
        *self.input_simulation.borrow_mut() = Some(simulation);
    }

    pub(crate) fn input_mut<R>(
        &self,
        change: impl FnOnce(&mut dyn InputSimulation) -> R,
    ) -> Option<R> {
        let mut simulation = self.input_simulation.borrow_mut();
        simulation.as_deref_mut().map(change)
    }

    pub(crate) fn input_as<T: 'static, R>(&self, read: impl FnOnce(&T) -> R) -> Option<R> {
        let simulation = self.input_simulation.borrow();
        let simulation = simulation.as_deref()?.as_any().downcast_ref::<T>()?;
        Some(read(simulation))
    }

    pub(crate) fn show_mouse(&self, viewport: Rect) {
        self.mouse_viewport.set(Some(viewport));
    }

    pub(crate) fn pixels_per_point(&self) -> Option<f32> {
        self.simulated_pixels_per_point.get()
    }

    pub(crate) fn set_pixels_per_point(&self, pixels_per_point: Option<f32>) {
        self.simulated_pixels_per_point.set(pixels_per_point);
    }

    pub(crate) fn screen(&self) -> Option<ScreenSimulation> {
        self.screen_simulation.get()
    }

    pub(crate) fn set_screen(&self, simulation: Option<ScreenSimulation>) {
        self.screen_simulation.set(simulation);
    }

    /// The simulated screen's scale the inspector set; views read the one their document is
    /// shown at, `Document::screen_scale`.
    pub(crate) fn screen_scale(&self) -> f32 {
        self.screen_scale.get()
    }

    pub(crate) fn set_screen_scale(&self, scale: f32) {
        self.screen_scale.set(scale);
    }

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
