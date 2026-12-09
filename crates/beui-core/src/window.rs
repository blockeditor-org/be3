pub(crate) mod hosted;

/// What a window with `WindowSpec::fit` is sized to (`Document::fit_window_to`): its frame's
/// content, another node (an overlay's content, such as an app's menu), or a given size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowFit {
    Content,
    Node(beui_types::NodeId),
    Size(beui_types::Vec2),
}

use beui_types::Color32;
use beui_types::Vec2;

pub use beui_types::window::TabEnd;
use beui_types::window::WindowRequests;

/// Which `Window`s the host opens as real windows; the rest show as overlays inside the
/// window they were opened in. A platform may move between these, and a `Window` follows,
/// reopening as a window or an overlay from the frame the hosting changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum WindowHosting {
    /// Every `Window` is shown inside the main one.
    #[default]
    None,
    /// Only windows opened with a `WindowPlacement::Host` the platform handed out, so an
    /// app's docked windows stay inside its region.
    Placed,
    /// Every window, as the space layer does. `Context::opens_windows` is true only here.
    Any,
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
    pub cursor_image: Option<beui_types::CursorImage>,
    pub typed: u64,
    pub appearance: Appearance,
}

use beui_types::SystemBars;

#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    pub clear_color: Color32,
    pub title: Option<String>,
    pub notice: Option<String>,
    pub system_bars: SystemBars,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            clear_color: Color32::BLACK,
            title: None,
            notice: None,
            system_bars: SystemBars::default(),
        }
    }
}

impl WindowState {
    pub(crate) fn begin_frame(&mut self, typed: bool) {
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
    keyboard: std::cell::Cell<Option<bool>>,
    touchscreen: std::cell::Cell<Option<bool>>,
    preferences: std::cell::Cell<Option<beui_types::PreferenceLayer>>,
    refresh: std::cell::Cell<Option<std::time::Duration>>,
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

    pub fn refreshes_every(&self, interval: std::time::Duration) {
        self.0.refresh.set(Some(interval));
    }

    pub fn take_refresh(&self) -> Option<std::time::Duration> {
        self.0.refresh.take()
    }

    pub fn keyboard_attached(&self, attached: bool) {
        self.0.keyboard.set(Some(attached));
    }

    pub fn touchscreen_attached(&self, attached: bool) {
        self.0.touchscreen.set(Some(attached));
    }

    pub fn system_preferences(&self, preferences: beui_types::PreferenceLayer) {
        self.0.preferences.set(Some(preferences));
    }

    pub fn take_system_preferences(&self) -> Option<beui_types::PreferenceLayer> {
        self.0.preferences.take()
    }

    pub fn take_keyboard(&self) -> Option<bool> {
        self.0.keyboard.take()
    }

    pub fn take_touchscreen(&self) -> Option<bool> {
        self.0.touchscreen.take()
    }

    pub fn pending(&self) -> bool {
        self.0.fullscreen.get().is_some()
            || self.0.size.get().is_some()
            || self.0.scale.get().is_some()
            || self.0.keyboard.get().is_some()
            || self.0.touchscreen.get().is_some()
            || self.0.preferences.get().is_some()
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
