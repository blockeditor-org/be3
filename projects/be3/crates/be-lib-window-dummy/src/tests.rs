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

use crate::platform::FRAME_INTERVAL;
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

/// An app of what it does as it is resumed and at each frame, the last its last.
struct Scripted<R, F> {
    windows: Vec<AppWindow>,
    resumed: R,
    frame: F,
    exited: bool,
}

/// A frame that asks for the next in `repaint_after`.
fn next_in(repaint_after: Duration) -> Frame {
    Frame {
        pending: false,
        deferred: false,
        repaint: false,
        repaint_after,
        animating: false,
        unpaced: false,
    }
}

impl<R, F> App for Scripted<R, F>
where
    R: FnMut(&Setup) -> Option<AppWindow>,
    F: FnMut(&[AppWindow], &mut dyn PlatformHandle) -> Option<Frame>,
{
    fn app_id(&self) -> Option<String> {
        None
    }

    fn windows(&self) -> &[AppWindow] {
        &self.windows
    }

    fn resumed(&mut self, platform: &mut dyn PlatformHandle) -> Result<(), String> {
        let mut setup = Setup::new(be_lib_window_system::app::Waker::new(|| {}));
        platform.provide(&mut setup);
        self.windows.extend((self.resumed)(&setup));
        Ok(())
    }

    fn suspended(&mut self) {}

    fn event(&mut self, _event: Event) {}

    fn has_events(&self) -> bool {
        false
    }

    fn frame(&mut self, platform: &mut dyn PlatformHandle, _safe_area: SafeArea) -> Option<Frame> {
        let frame = (self.frame)(&self.windows, platform);
        self.exited = frame.is_none();
        frame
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

mod a_window_placed_on_the_second_display_opens_there_at_its_size;
mod an_animation_woken_before_the_next_refresh_waits_for_it;
