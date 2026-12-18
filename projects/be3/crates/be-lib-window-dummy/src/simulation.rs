use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::platform::PlatformHandle;
use be_lib_window_system::window::{MAX_PIXELS, Resize, WindowReports, WindowSize};
use be_lib_geometry::Vec2;
use be_lib_ui_types::WindowId;
use be_lib_window_system::app::Waker;
use be_lib_window_system::platform::Surface;

/// The dummy platform's window: keeps the clip last copied, which pastes
/// back every representation it holds, has a share sheet only when a test gives it
/// one (`share_sheet`), keeping what is handed to it in `shared`, grows to `screen` for fullscreen, and reports its size,
/// scale and fullscreen through `WindowReports` like a real window. It is the
/// only window `PlatformHandle::resize` works on.
pub struct Simulation {
    pub window: WindowSize,
    pub screen: Vec2,
    pub fullscreen: bool,
    pub clipboard: Option<Clip>,
    pub share_sheet: bool,
    pub shared: Vec<Clip>,
    reports: WindowReports,
    /// What wakes the app from another thread (`Dummy`'s run).
    waker: Option<Waker>,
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
            reports,
            waker: None,
        };
        simulation.report_size();
        simulation
    }

    pub fn shown(&self) -> Vec2 {
        match self.fullscreen {
            true => self.screen,
            false => self.window.size,
        }
    }

    pub fn physical(&self) -> (u32, u32) {
        let shown = self.shown() * self.window.scale;
        (
            shown.x.round().max(1.0) as u32,
            shown.y.round().max(1.0) as u32,
        )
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
        let (width, height) = self.physical();
        (window == WindowId::MAIN).then_some(Surface::Offscreen { width, height })
    }

    fn window_size(&self, window: WindowId) -> Option<(u32, u32)> {
        (window == WindowId::MAIN).then(|| self.physical())
    }

    fn copy(&mut self, clip: Clip) {
        self.clipboard = Some(clip);
    }

    fn share(&mut self, clip: Clip) {
        self.shared.push(clip);
    }

    fn has_share_sheet(&self) -> bool {
        self.share_sheet
    }

    fn paste(&mut self, formats: &[String], answer: PasteAnswer) {
        match &self.clipboard {
            Some(clip) => clip.resolve(formats, move |item| answer.send(item)),
            None => answer.send(None),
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
