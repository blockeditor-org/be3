//! What a program's window shows and what its platform reports of it.

use be_lib_geometry::Vec2;
use be_lib_ui_types::PreferenceLayer;
use be_lib_ui_types::window::WindowRequests;

use crate::app::SafeArea;

/// A colour as the window system takes one: sRGB red, green, blue and alpha, not premultiplied.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Rgba(pub [u8; 4]);

impl Rgba {
    pub const BLACK: Self = Self([0, 0, 0, 255]);
    pub const TRANSPARENT: Self = Self([0, 0, 0, 0]);
}

/// A cursor as the window system draws one: `width` by `height` pixels of `rgba` (sRGB, not
/// premultiplied, row by row), its hotspot in pixels from the top left.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CursorPixels {
    pub width: u32,
    pub height: u32,
    pub hotspot: (u32, u32),
    pub rgba: std::sync::Arc<[u8]>,
}

/// The shape of a window's icon: how much of each pixel it covers, row by row, `side` pixels
/// square. The platform chooses its colours, and what it stands on.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Icon {
    pub side: u32,
    pub coverage: std::sync::Arc<[u8]>,
}

/// Whether the theme behind a phone's status and navigation bars is light or dark.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum SystemBars {
    Light,
    #[default]
    Dark,
}

impl SystemBars {
    /// The bars that suit a window of the colour `background`.
    pub fn over(background: Rgba) -> Self {
        let Rgba([red, green, blue, _]) = background;
        let luma = 299 * u32::from(red) + 587 * u32::from(green) + 114 * u32::from(blue);
        match luma >= 128_000 {
            true => Self::Light,
            false => Self::Dark,
        }
    }
}

pub const MAX_PIXELS: f32 = 8192.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowSize {
    pub size: Vec2,
    pub scale: f32,
}

impl WindowSize {
    pub fn parse(text: &str) -> Option<Self> {
        let (size, scale) = match text.split_once('@') {
            Some((size, scale)) => (
                size,
                scale
                    .parse::<f32>()
                    .ok()
                    .filter(|scale| scale.is_finite() && *scale > 0.0)?,
            ),
            None => (text, 1.0),
        };
        let (width, height) = size.split_once('x')?;
        let size = Vec2::new(width.parse().ok()?, height.parse().ok()?);
        Some(Self { size, scale }).filter(Self::fits)
    }

    pub fn fits(&self) -> bool {
        let fits = |length: f32| {
            (1.0..=MAX_PIXELS).contains(&length)
                && (1.0..=MAX_PIXELS).contains(&(length * self.scale))
        };
        fits(self.size.x) && fits(self.size.y)
    }
}

pub enum Resize {
    Window(WindowSize),
    Screen(Vec2),
}

#[derive(Clone, Debug, Default, PartialEq)]
/// What the window shows for the program, filled by the `Context` during a frame.
/// The runner calls `Platform::show_window` only when it differs from the last
/// one shown, so a new field needs handling in every platform that acts on it.
pub struct WindowState {
    pub requests: WindowRequests,
    pub cursor_image: Option<CursorPixels>,
    pub typed: u64,
    pub appearance: Appearance,
}

/// What a window has to show, as its program says. A platform keeps a window that has shown
/// nothing yet from being seen where it can, however it does that; one that was seen stays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Readiness {
    /// Nothing yet.
    Nothing,
    /// That it loads, and no more. A platform that says so itself meanwhile goes on.
    Loading,
    #[default]
    Ready,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    pub readiness: Readiness,
    pub clear_color: Rgba,
    pub title: Option<String>,
    /// What stands for the window beside its title where the system lists it.
    pub icon: Option<Icon>,
    pub notice: Option<String>,
    pub system_bars: SystemBars,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            readiness: Readiness::Ready,
            clear_color: Rgba::BLACK,
            title: None,
            icon: None,
            notice: None,
            system_bars: SystemBars::default(),
        }
    }
}

impl WindowState {
    /// Starts a frame's state from the last one's: requests but the pointer lock and the cursor
    /// are made again each frame, and the appearance stays until changed.
    pub fn begin_frame(&mut self, typed: bool) {
        *self = Self {
            requests: WindowRequests {
                pointer_locked: self.requests.pointer_locked,
                ..WindowRequests::default()
            },
            cursor_image: None,
            appearance: std::mem::take(&mut self.appearance),
            typed: self.typed.wrapping_add(u64::from(typed)),
        };
    }

    pub fn scaled(mut self, scale: f32) -> Self {
        if let Some(area) = &mut self.requests.ime {
            area.rect = area.rect.scaled(scale);
            area.cursor = area.cursor.scaled(scale);
        }
        self
    }
}

#[derive(Default)]
struct Reported {
    fullscreen: std::cell::Cell<Option<bool>>,
    size: std::cell::Cell<Option<(u32, u32)>>,
    scale: std::cell::Cell<Option<f32>>,
    origin: std::cell::Cell<Option<be_lib_geometry::Pos2>>,
    keyboard: std::cell::Cell<Option<bool>>,
    touchscreen: std::cell::Cell<Option<bool>>,
    preferences: std::cell::Cell<Option<PreferenceLayer>>,
    refresh: std::cell::Cell<Option<std::time::Duration>>,
    refreshed: std::cell::Cell<Option<Refreshed>>,
    utc_offset: std::cell::Cell<Option<i32>>,
    /// The offset last reported, which is reported again only once it changes.
    zone: std::cell::Cell<Option<i32>>,
    shown: std::cell::Cell<Option<std::time::Instant>>,
    covered: std::cell::Cell<Option<SafeArea>>,
}

/// A refresh of the display, and how word of it came to the thread that draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refreshed {
    pub at: std::time::Instant,
    /// When the system told the program of it.
    pub told: std::time::Instant,
    /// When the thread that draws took that in.
    pub heard: std::time::Instant,
}

#[derive(Clone, Default)]
pub struct WindowReports(std::rc::Rc<Reported>);

impl WindowReports {
    pub fn fullscreen(&self, fullscreen: bool) {
        self.0.fullscreen.set(Some(fullscreen));
    }

    pub fn resized(&self, width: u32, height: u32) {
        self.0.size.set(Some((width, height)));
    }

    pub fn scaled(&self, pixels_per_point: f32) {
        self.0.scale.set(Some(pixels_per_point));
    }

    /// The window's top left moved to `origin`, in the desktop's logical pixels: where a window
    /// placed on a display shows.
    pub fn moved(&self, origin: be_lib_geometry::Pos2) {
        self.0.origin.set(Some(origin));
    }

    pub fn take_origin(&self) -> Option<be_lib_geometry::Pos2> {
        self.0.origin.take()
    }

    /// The window's edges are covered by `area` from now on, which its content keeps clear of.
    pub fn covered(&self, area: SafeArea) {
        self.0.covered.set(Some(area));
    }

    pub fn take_covered(&self) -> Option<SafeArea> {
        self.0.covered.take()
    }

    pub fn refreshes_every(&self, interval: std::time::Duration) {
        self.0.refresh.set(Some(interval));
    }

    pub fn take_refresh(&self) -> Option<std::time::Duration> {
        self.0.refresh.take()
    }

    /// The next frame begins with the display's refresh `refreshed`, whose time it shows, so
    /// what moves goes as far each frame however late the frame came to run.
    pub fn refreshed(&self, refreshed: Refreshed) {
        self.0.refreshed.set(Some(refreshed));
    }

    pub fn take_refreshed(&self) -> Option<Refreshed> {
        self.0.refreshed.take()
    }

    /// The display showed what was last presented `at`.
    pub fn shown(&self, at: std::time::Instant) {
        self.0.shown.set(Some(at));
    }

    pub fn take_shown(&self) -> Option<std::time::Instant> {
        self.0.shown.take()
    }

    pub fn keyboard_attached(&self, attached: bool) {
        self.0.keyboard.set(Some(attached));
    }

    pub fn touchscreen_attached(&self, attached: bool) {
        self.0.touchscreen.set(Some(attached));
    }

    pub fn system_preferences(&self, preferences: PreferenceLayer) {
        self.0.preferences.set(Some(preferences));
    }

    pub fn take_system_preferences(&self) -> Option<PreferenceLayer> {
        self.0.preferences.take()
    }

    pub fn take_keyboard(&self) -> Option<bool> {
        self.0.keyboard.take()
    }

    pub fn take_touchscreen(&self) -> Option<bool> {
        self.0.touchscreen.take()
    }

    /// Where the device is, its time is `seconds` ahead of UTC. A platform says so of the main
    /// window as each frame starts, which costs nothing where it is as it was.
    pub fn utc_offset(&self, seconds: i32) {
        if self.0.zone.replace(Some(seconds)) != Some(seconds) {
            self.0.utc_offset.set(Some(seconds));
        }
    }

    /// The offset, if it changed.
    pub fn take_utc_offset(&self) -> Option<i32> {
        self.0.utc_offset.take()
    }

    pub fn pending(&self) -> bool {
        self.0.fullscreen.get().is_some()
            || self.0.size.get().is_some()
            || self.0.scale.get().is_some()
            || self.0.origin.get().is_some()
            || self.0.covered.get().is_some()
            || self.0.keyboard.get().is_some()
            || self.0.touchscreen.get().is_some()
            || self.0.preferences.get().is_some()
            || self.0.utc_offset.get().is_some()
    }

    pub fn take_fullscreen(&self) -> Option<bool> {
        self.0.fullscreen.take()
    }

    pub fn take_size(&self) -> Option<(u32, u32)> {
        self.0.size.take()
    }

    pub fn take_scale(&self) -> Option<f32> {
        self.0.scale.take()
    }
}
