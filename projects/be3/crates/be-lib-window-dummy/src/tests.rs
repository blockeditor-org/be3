use std::cell::RefCell;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use be_lib_geometry::{Pos2, Vec2};
use be_lib_ui_types::WindowId;
use be_lib_ui_types::window::WindowPlacement;
use be_lib_window_system::app::{
    AccessibilityRequest, App, AppWindow, Frame, Lifecycle, SafeArea, Setup,
};
use be_lib_window_system::display::Displays;
use be_lib_window_system::event::Event;
use be_lib_window_system::platform::{Platform, PlatformHandle, Surface};
use be_lib_window_system::window::WindowSize;

use crate::{Dummy, side_by_side};

/// What a window was reported in one frame, and the offscreen surface it was given.
#[derive(Debug, PartialEq)]
struct Seen {
    window: WindowId,
    size: Option<(u32, u32)>,
    scale: Option<f32>,
    origin: Option<Pos2>,
    surface: Option<(u32, u32)>,
}

/// An app that opens a window on the second display it is handed, and keeps what each of its
/// windows was reported and given until the second has its size.
struct OnTheSecondDisplay {
    windows: Vec<AppWindow>,
    seen: Rc<RefCell<Vec<Seen>>>,
    exited: bool,
}

impl App for OnTheSecondDisplay {
    fn app_id(&self) -> Option<String> {
        None
    }

    fn windows(&self) -> &[AppWindow] {
        &self.windows
    }

    fn resumed(&mut self, platform: &mut dyn PlatformHandle) -> Result<(), String> {
        let mut setup = Setup::new(be_lib_window_system::app::Waker::new(|| {}));
        platform.provide(&mut setup);
        let displays = setup.get::<Displays>().ok_or("no displays")?;
        let second = &displays.displays()[1];
        self.windows.push(AppWindow::new(
            WindowId::from_raw(7),
            displays.placement(&second.id),
            second.size,
        ));
        Ok(())
    }

    fn suspended(&mut self) {}

    fn event(&mut self, _event: Event) {}

    fn has_events(&self) -> bool {
        false
    }

    fn frame(&mut self, platform: &mut dyn PlatformHandle, _safe_area: SafeArea) -> Option<Frame> {
        for window in &self.windows {
            let size = window.reports.take_size();
            let scale = window.reports.take_scale();
            let origin = window.reports.take_origin();
            if size.is_some() || scale.is_some() || origin.is_some() {
                let surface = match platform.surface(window.id) {
                    Some(Surface::Offscreen { width, height }) => Some((width, height)),
                    _ => None,
                };
                self.seen.borrow_mut().push(Seen {
                    window: window.id,
                    size,
                    scale,
                    origin,
                    surface,
                });
            }
        }
        self.exited = self
            .seen
            .borrow()
            .iter()
            .any(|seen| seen.window != WindowId::MAIN);
        (!self.exited).then_some(Frame {
            pending: false,
            deferred: false,
            repaint: false,
            repaint_after: Duration::MAX,
            animating: false,
            unpaced: false,
        })
    }

    fn present(&mut self) -> bool {
        false
    }

    fn lifecycle(&mut self, _change: Lifecycle) {}

    fn close_requested(&mut self) -> bool {
        true
    }

    fn accessibility(&mut self, _request: AccessibilityRequest) {}

    fn refresh_interval(&self) -> Option<Duration> {
        None
    }

    fn exit(&mut self) {
        self.exited = true;
    }

    fn exited(&self) -> bool {
        self.exited
    }

    fn outcome(&mut self) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(unix)]
mod a_program_hears_where_it_is_what_opens_it_and_that_the_system_stops_it;
mod a_window_placed_on_the_second_display_opens_there_at_its_size;
