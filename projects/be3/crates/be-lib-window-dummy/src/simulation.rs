use std::time::Duration;

use be_lib_geometry::Vec2;
use be_lib_ui_types::window::WindowPlacement;
use be_lib_ui_types::{MainPointer, PreferenceLayer, WindowId};
use be_lib_window_system::app::{AppWindow, Setup, Waker};
use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::display::{Display, Displays};
use be_lib_window_system::epaper::Epaper;
use be_lib_window_system::links::Unopened;
use be_lib_window_system::platform::PlatformHandle;
use be_lib_window_system::platform::Surface;
use be_lib_window_system::window::{MAX_PIXELS, Resize, WindowReports, WindowSize};

/// The dummy platform's window: keeps the clip last copied, which pastes
/// back every representation it holds, has a share sheet only when a test gives it
/// one (`share_sheet`), keeping what is handed to it in `shared`, opens no link but keeps each in
/// `opened` and answers as `unopened` says, grows to `screen` for fullscreen, and reports its
/// size, scale and fullscreen through `WindowReports` like a real window. It is the only window
/// `PlatformHandle::resize` works on.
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
    /// The windows the app placed on a display, and the display each is on.
    placed: Vec<(WindowId, Display)>,
    /// Its display's handle, on e-paper (`Dummy::epaper`).
    epaper: Option<Epaper>,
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
            placed: Vec::new(),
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

    /// Opens each window `windows` places on a display that it has not opened, at that
    /// display's size, scale and place, reporting them through the window's reports, and
    /// forgets each the list no longer names. Whether it opened one.
    pub fn place(&mut self, windows: &[AppWindow]) -> bool {
        let Some(displays) = &self.displays else {
            return false;
        };
        self.placed
            .retain(|(placed, _)| windows.iter().any(|window| window.id == *placed));
        let mut opened = false;
        for window in windows.iter().skip(1) {
            if self.placed.iter().any(|(placed, _)| *placed == window.id) {
                continue;
            }
            let WindowPlacement::Host(placement) = &window.placement else {
                continue;
            };
            let Some(display) = displays
                .placed(placement)
                .and_then(|id| displays.display(&id))
            else {
                continue;
            };
            let (width, height) = pixels(display.size, display.scale);
            window.reports.scaled(display.scale);
            window.reports.resized(width, height);
            window.reports.moved(display.position);
            self.placed.push((window.id, display));
            opened = true;
        }
        opened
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
        Some(Surface::Offscreen { width, height })
    }

    fn window_size(&self, window: WindowId) -> Option<(u32, u32)> {
        if window == WindowId::MAIN {
            return Some(self.physical());
        }
        let (_, display) = self.placed.iter().find(|(placed, _)| *placed == window)?;
        Some(pixels(display.size, display.scale))
    }

    fn provide(&self, setup: &mut Setup) {
        if let Some(displays) = &self.displays {
            setup.provide(displays.clone());
        }
        if let Some(epaper) = &self.epaper {
            setup.provide(epaper.clone());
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

/// `size` logical pixels at `scale`, in whole physical pixels, at least one each way.
fn pixels(size: Vec2, scale: f32) -> (u32, u32) {
    let shown = size * scale;
    (
        shown.x.round().max(1.0) as u32,
        shown.y.round().max(1.0) as u32,
    )
}
