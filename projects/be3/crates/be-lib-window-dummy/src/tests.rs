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
use be_lib_window_system::display::{Display, Displays};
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

/// What an app is called for that a test looks at.
enum Call<'a> {
    Resumed(&'a mut dyn PlatformHandle),
    Frame(&'a mut dyn PlatformHandle),
    Woken,
}

/// A frame that asks for no other.
const STILL: Frame = Frame {
    pending: false,
    deferred: false,
    repaint: false,
    repaint_after: Duration::MAX,
    animating: false,
    unpaced: false,
};

/// An app that has `act` answer each `Call` with its windows at hand, and ends with the frame it
/// answers with none.
struct Acting<F> {
    windows: Vec<AppWindow>,
    act: F,
    exited: bool,
}

impl<F: FnMut(&mut Vec<AppWindow>, Call) -> Option<Frame> + 'static> App for Acting<F> {
    fn app_id(&self) -> Option<String> {
        None
    }

    fn windows(&self) -> &[AppWindow] {
        &self.windows
    }

    fn resumed(&mut self, platform: &mut dyn PlatformHandle) -> Result<(), String> {
        (self.act)(&mut self.windows, Call::Resumed(platform));
        Ok(())
    }

    fn suspended(&mut self) {}

    fn event(&mut self, _event: Event) {}

    fn has_events(&self) -> bool {
        false
    }

    fn frame(&mut self, platform: &mut dyn PlatformHandle, _safe_area: SafeArea) -> Option<Frame> {
        let frame = (self.act)(&mut self.windows, Call::Frame(platform));
        self.exited = frame.is_none();
        frame
    }

    fn woken(&mut self) {
        (self.act)(&mut self.windows, Call::Woken);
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

/// Runs an app that acts as `act` in a window of `size`, on `displays` if any, until it ends.
fn runs(
    size: WindowSize,
    displays: Vec<Display>,
    act: impl FnMut(&mut Vec<AppWindow>, Call) -> Option<Frame> + 'static,
) {
    let dummy = Dummy {
        window: size,
        screen: None,
        displays,
        epaper: false,
    };
    let app = Acting {
        windows: vec![AppWindow::new(
            WindowId::MAIN,
            WindowPlacement::AtPointer,
            size.size,
        )],
        act,
        exited: false,
    };
    let mut running = Box::new(dummy).run(Box::new(app));
    let Poll::Ready(outcome) = running
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    else {
        panic!("the dummy runs to its end in one poll");
    };
    outcome.unwrap();
}

mod a_window_placed_on_the_second_display_opens_there_at_its_size;
mod an_app_woken_while_its_next_frame_waits_goes_on_before_it;
