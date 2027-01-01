use std::time::Duration;

use be_lib_geometry::{Pos2, Vec2};
use be_lib_ui_types::window::{WindowPlacement, WindowReport};
use be_lib_ui_types::{MainPointer, PreferenceLayer, WindowId};
use be_lib_window_system::app::{App, Setup, Waker};
use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::display::Displays;
use be_lib_window_system::epaper::Epaper;
use be_lib_window_system::event::Event;
use be_lib_window_system::links::Unopened;
use be_lib_window_system::platform::PlatformHandle;
use be_lib_window_system::platform::Surface;
use be_lib_window_system::top_level::TopLevels;
use be_lib_window_system::window::{MAX_PIXELS, Resize, WindowReports, WindowSize};

/// The dummy platform's window: keeps the clip last copied, which pastes
/// back every representation it holds, has a share sheet only when a test gives it
/// one (`share_sheet`), keeping what is handed to it in `shared`, opens no link but keeps each in
/// `opened` and answers as `unopened` says, grows to `screen` for fullscreen, and reports its
/// size, scale and fullscreen through `WindowReports` like a real window. It is the only window
/// `PlatformHandle::resize` works on.
///
/// With displays, each window the app places on one opens there. Opening top-level windows
/// (`open_top_levels`), each opens as one of the main window's size with the keyboard, beside the
/// others, and may be covered, shown again and closed as the system does of a phone's.
pub struct Simulation {
    pub window: WindowSize,
    pub screen: Vec2,
    pub fullscreen: bool,
    pub clipboard: Option<Clip>,
    pub share_sheet: bool,
    pub shared: Vec<Clip>,
    pub opened: Vec<String>,
    /// Why a link does not open, as where a browser blocks the tab.
    pub unopened: Option<Unopened>,
    /// The threads the last frame that presented worked on, and for how long.
    pub worked: Option<(Vec<i32>, Duration)>,
    reports: WindowReports,
    /// What wakes the app from another thread (`Dummy`'s run).
    waker: Option<Waker>,
    /// The displays it shows windows on, when it has any (`Dummy::displays`).
    displays: Option<Displays>,
    /// Whether it opens top-level windows on request (`Dummy::top_levels`).
    top_levels: bool,
    /// The windows the app placed on a display or opened as top-level ones, as each opened.
    placed: Vec<Placed>,
    /// The windows covered whole, which have nothing to draw into.
    covered: Vec<WindowId>,
    /// The window with the keyboard, once a top-level one opened.
    focused: WindowId,
    /// The window the app asked to have brought before the person.
    raised: Option<WindowId>,
    /// Its display's handle, on e-paper (`Dummy::epaper`).
    epaper: Option<Epaper>,
}

/// A window open beside the main one.
struct Placed {
    window: WindowId,
    size: WindowSize,
    /// Whether it is a top-level one.
    alone: bool,
}

impl Simulation {
    pub fn new(window: WindowSize, screen: Option<Vec2>, reports: WindowReports) -> Self {
        let simulation = Self {
            window,
            screen: screen.unwrap_or(window.size),
            fullscreen: false,
            clipboard: None,
            share_sheet: false,
            shared: Vec::new(),
            opened: Vec::new(),
            unopened: None,
            worked: None,
            reports,
            waker: None,
            displays: None,
            top_levels: false,
            placed: Vec::new(),
            covered: Vec::new(),
            focused: WindowId::MAIN,
            raised: None,
            epaper: None,
        };
        simulation.report_size();
        simulation.set_utc_offset(0);
        simulation
    }

    /// Is where the time is `seconds` ahead of UTC, which is UTC until this is called. `Dummy`
    /// runs where the device is.
    pub fn set_utc_offset(&self, seconds: i32) {
        self.reports.utc_offset(seconds);
    }

    pub fn shown(&self) -> Vec2 {
        match self.fullscreen {
            true => self.screen,
            false => self.window.size,
        }
    }

    pub fn physical(&self) -> (u32, u32) {
        pixels(self.shown(), self.window.scale)
    }

    /// Shows windows on `displays`, which it hands the app through `Setup`.
    pub fn show_displays(&mut self, displays: Displays) {
        self.displays = Some(displays);
    }

    /// Opens top-level windows on request, as it tells the app through `Setup` (`TopLevels`).
    pub fn open_top_levels(&mut self) {
        self.top_levels = true;
    }

    /// Is pointed at by finger, with no mouse.
    pub fn be_touched(&mut self) {
        self.reports.system_preferences(PreferenceLayer {
            pointer: Some(MainPointer::Coarse),
            ..PreferenceLayer::EMPTY
        });
    }

    /// Is an e-paper tablet: a touchscreen with no keyboard, whose refresh has nothing to clear.
    pub fn be_epaper(&mut self) {
        self.reports.keyboard_attached(false);
        self.reports.touchscreen_attached(true);
        self.reports.system_preferences(PreferenceLayer {
            pointer: Some(MainPointer::Coarse),
            ..Epaper::preferences()
        });
        self.epaper = Some(Epaper::new(|| {}));
    }

    /// Opens each window `app` placed on a display that it has not opened, at that display's
    /// size, scale and place, and each it placed as a top-level one, in front of the others,
    /// reporting them through the window's reports, and lets go of each it no longer names.
    /// Shows the one it was asked to raise. Whether it opened one.
    pub fn place(&mut self, app: &mut dyn App) -> bool {
        if let Some(raised) = self.raised.take() {
            if self.covered.contains(&raised) {
                self.uncover(app, raised);
            }
            self.focus(app, raised);
        }
        let gone = |placed: &Placed| !app.windows().iter().any(|shown| shown.id == placed.window);
        let focus_gone = self
            .placed
            .iter()
            .any(|placed| gone(placed) && placed.window == self.focused);
        self.placed.retain(|placed| !gone(placed));
        if focus_gone {
            self.focused = WindowId::MAIN;
            app.event(focus(WindowId::MAIN, true));
        }
        let mut opened = Vec::new();
        for window in app.windows().iter().skip(1) {
            if self.placed.iter().any(|placed| placed.window == window.id) {
                continue;
            }
            let Some((size, origin)) = self.opening(&window.placement) else {
                continue;
            };
            let (width, height) = pixels(size.size, size.scale);
            window.reports.scaled(size.scale);
            window.reports.resized(width, height);
            if let Some(origin) = origin {
                window.reports.moved(origin);
            }
            opened.push(Placed {
                window: window.id,
                size,
                alone: origin.is_none(),
            });
        }
        let any = !opened.is_empty();
        for placed in opened {
            let (window, alone) = (placed.window, placed.alone);
            self.placed.push(placed);
            if alone {
                self.focus(app, window);
            }
        }
        any
    }

    /// The size a window placed at `placement` opens at, and where, on a display: none where it is
    /// shown nowhere.
    fn opening(&self, placement: &WindowPlacement) -> Option<(WindowSize, Option<Pos2>)> {
        if self.top_levels && *placement == TopLevels::placement() {
            return Some((self.window, None));
        }
        let (WindowPlacement::Host(placement), Some(displays)) = (placement, &self.displays) else {
            return None;
        };
        let display = displays.display(&displays.placed(placement)?)?;
        let size = WindowSize {
            size: display.size,
            scale: display.scale,
        };
        Some((size, Some(display.position)))
    }

    /// Gives `window` the keyboard, of the main one and the top-level ones.
    pub fn focus(&mut self, app: &mut dyn App, window: WindowId) {
        let left = std::mem::replace(&mut self.focused, window);
        if left != window {
            app.event(focus(left, false));
        }
        app.event(focus(window, true));
    }

    /// Covers `window` whole: what it drew into is gone, and it stays open.
    pub fn cover(&mut self, app: &mut dyn App, window: WindowId) {
        if !self.covered.contains(&window) {
            self.covered.push(window);
            app.suspended(window);
        }
    }

    /// Shows `window` again, with something else to draw into.
    pub fn uncover(&mut self, app: &mut dyn App, window: WindowId) {
        self.covered.retain(|covered| *covered != window);
        if window.is_main() {
            app.resumed(self)
                .expect("the app draws to its window again");
        }
    }

    /// Closes the top-level `window` as the person does from outside the app, which hears of it.
    pub fn close(&mut self, app: &mut dyn App, window: WindowId) {
        self.placed.retain(|placed| placed.window != window);
        self.covered.retain(|covered| *covered != window);
        app.event(WindowReport::Closed(window).into());
        if self.focused == window {
            self.focused = WindowId::MAIN;
            app.event(focus(WindowId::MAIN, true));
        }
    }

    /// Has `waker` wake the app from another thread.
    pub fn wake_with(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    fn report_size(&self) {
        let (width, height) = self.physical();
        self.reports.resized(width, height);
        self.reports.scaled(self.window.scale);
    }
}

impl PlatformHandle for Simulation {
    fn waker(&self) -> Option<Waker> {
        self.waker.clone()
    }

    fn surface(&self, window: WindowId) -> Option<Surface> {
        let (width, height) = self.window_size(window)?;
        if self.covered.contains(&window) {
            return None;
        }
        Some(Surface::Offscreen { width, height })
    }

    fn window_size(&self, window: WindowId) -> Option<(u32, u32)> {
        if window == WindowId::MAIN {
            return Some(self.physical());
        }
        let placed = self.placed.iter().find(|placed| placed.window == window)?;
        Some(pixels(placed.size.size, placed.size.scale))
    }

    fn provide(&self, setup: &mut Setup) {
        if let Some(displays) = &self.displays {
            setup.provide(displays.clone());
        }
        if self.top_levels {
            setup.provide(TopLevels);
        }
        if let Some(epaper) = &self.epaper {
            setup.provide(epaper.clone());
        }
    }

    fn raise_window(&mut self, window: WindowId) {
        if self.top_levels {
            self.raised = Some(window);
        }
    }

    fn copy(&mut self, clip: Clip) {
        self.clipboard = Some(clip);
    }

    fn share(&mut self, clip: Clip) {
        self.shared.push(clip);
    }

    fn frame_worked(&mut self, threads: &[i32], worked: Duration, _refresh: Duration) -> bool {
        self.worked = Some((threads.to_vec(), worked));
        false
    }

    fn open_link(&mut self, url: &str) -> Result<(), Unopened> {
        self.opened.push(url.to_owned());
        self.unopened.clone().map_or(Ok(()), Err)
    }

    fn has_share_sheet(&self) -> bool {
        self.share_sheet
    }

    fn paste(&mut self, formats: &[String], answer: PasteAnswer) {
        match &self.clipboard {
            Some(clip) => clip.resolve(formats, move |item| answer.send(item)),
            // Whoever set none hands the paste in as input.
            None => drop(answer),
        }
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        if self.fullscreen != fullscreen {
            self.fullscreen = fullscreen;
            self.reports.fullscreen(fullscreen);
            self.report_size();
        }
    }

    fn resize(&mut self, resize: Resize) -> Result<(), String> {
        let (window, screen) = match resize {
            Resize::Window(window) => (window, self.screen),
            Resize::Screen(screen) => (self.window, screen),
        };
        let shown = WindowSize {
            size: screen,
            scale: window.scale,
        };
        if !shown.fits() {
            return Err(format!(
                "a {}x{} screen at scale {} is more than {} pixels across",
                screen.x, screen.y, window.scale, MAX_PIXELS
            ));
        }
        self.window = window;
        self.screen = screen;
        self.report_size();
        Ok(())
    }
}

fn focus(window: WindowId, focused: bool) -> Event {
    WindowReport::Focused { window, focused }.into()
}

/// `size` logical pixels at `scale`, in whole physical pixels, at least one each way.
fn pixels(size: Vec2, scale: f32) -> (u32, u32) {
    let shown = size * scale;
    (
        shown.x.round().max(1.0) as u32,
        shown.y.round().max(1.0) as u32,
    )
}
