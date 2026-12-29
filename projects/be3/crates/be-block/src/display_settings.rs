use std::time::Duration;

use be_block_model::{Document, Edit, Map, Model, ObjectId};
use be_wasm_schema::Schema;
use uuid::Uuid;

use be_block_content::Root;
use be_block_content::layered::{Layered, union};
use be_block_content::setting::Setting;
pub use be_lib_ui_preferences::{
    CanvasTouch, DisplayMode, DisplayUse, GlassUse, Motion, PreferenceLayer, Rotation, ThemeKind,
};
use be_lib_ui_preferences::{
    DEFAULT_IDLE_MINUTES, DEFAULT_KEYBOARD_PERCENT, DEFAULT_SCALE_PERCENT, TextScale,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum ScreenOff {
    After { minutes: u32 },
    Never,
}

impl ScreenOff {
    pub const DEFAULT: Self = Self::After {
        minutes: DEFAULT_IDLE_MINUTES,
    };

    pub fn after(self) -> Option<Duration> {
        match self {
            Self::After { minutes } => Some(Duration::from_secs(u64::from(minutes.max(1)) * 60)),
            Self::Never => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum LockAfter {
    WithScreens,
    After { minutes: u32 },
    Never,
}

impl LockAfter {
    pub const DEFAULT: Self = Self::WithScreens;

    pub fn after(self, screen_off: ScreenOff) -> Option<Duration> {
        match self {
            Self::WithScreens => screen_off.after(),
            Self::After { minutes } => ScreenOff::After { minutes }.after(),
            Self::Never => None,
        }
    }
}

/// A screen's settings as they read (`DisplaySettings::screen`): each is kept in a map of its
/// own, keyed by the screen, so an edit of one never puts back another written meanwhile.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScreenSettings {
    pub mode: Option<DisplayMode>,
    pub rotation: Option<Rotation>,
    pub scale_percent: Option<u32>,
    pub used: Option<DisplayUse>,
}

#[derive(Clone, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Arrangement {
    pub main: Option<String>,
    pub places: Vec<ScreenPlace>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct ScreenPlace {
    pub id: String,
    pub x: i32,
    pub y: i32,
}

impl Arrangement {
    pub fn place(&self, id: &str) -> Option<(i32, i32)> {
        self.places
            .iter()
            .find(|place| place.id == id)
            .map(|place| (place.x, place.y))
    }
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct DisplaySettings {
    pub theme: Option<ThemeKind>,
    pub scale_percent: Option<u32>,
    /// Each screen's mode, rotation, scale and use, by the screen's id, a map apiece.
    pub screen_modes: Map<String, DisplayMode>,
    pub screen_rotations: Map<String, Rotation>,
    pub screen_scale_percents: Map<String, u32>,
    pub screen_uses: Map<String, DisplayUse>,
    pub rotate_in_bar: Option<bool>,
    pub screen_off: Option<ScreenOff>,
    pub lock_after: Option<LockAfter>,
    pub motion: Option<Motion>,
    pub glass: Option<GlassUse>,
    pub canvas_touch: Option<CanvasTouch>,
    pub keyboard_percent: Option<u32>,
    pub docks: Map<String, Vec<u8>>,
    pub keyboard_in_bar: Option<bool>,
    pub arrangement: Option<Arrangement>,
    /// How large body text is, and all other text beside it, in points. None goes by the system and
    /// the main pointer.
    pub text_points: Option<u32>,
}

impl DisplaySettings {
    pub const SCALES: [u32; 9] = [75, 90, 100, 110, 125, 150, 175, 200, 250];
    pub const DEFAULT_SCALE: u32 = DEFAULT_SCALE_PERCENT;
    pub const TEXT_SIZES: [u32; 8] = [12, 13, 14, 15, 16, 18, 20, 24];
    pub const SCREEN_SCALES: [u32; 9] = [100, 125, 150, 175, 200, 225, 250, 275, 300];
    pub const KEYBOARD_HEIGHTS: [u32; 7] = [20, 25, 30, 35, 40, 45, 50];
    pub const DEFAULT_KEYBOARD_HEIGHT: u32 = DEFAULT_KEYBOARD_PERCENT;

    pub fn theme(&self) -> ThemeKind {
        self.theme.unwrap_or_default()
    }

    pub fn preferences(&self) -> PreferenceLayer {
        PreferenceLayer {
            theme: self.theme,
            motion: self.motion,
            canvas_touch: self.canvas_touch,
            chosen_text: self.text_size(),
            ..PreferenceLayer::EMPTY
        }
    }

    pub fn set_theme(theme: Option<ThemeKind>) -> Edit {
        Self::THEME.set(ObjectId::ROOT, &theme).into()
    }

    pub fn scale_percent(&self) -> u32 {
        self.scale_percent
            .filter(|percent| *percent > 0)
            .unwrap_or(Self::DEFAULT_SCALE)
    }

    pub fn set_scale_percent(percent: Option<u32>) -> Edit {
        Self::SCALE_PERCENT.set(ObjectId::ROOT, &percent).into()
    }

    fn text_size(&self) -> Option<TextScale> {
        let points = self.text_points.filter(|points| *points > 0)?;
        Some(TextScale::of_body(points as f32))
    }

    pub fn keyboard_percent(&self) -> u32 {
        self.keyboard_percent
            .filter(|percent| *percent > 0)
            .unwrap_or(Self::DEFAULT_KEYBOARD_HEIGHT)
    }

    pub fn screen(&self, id: &str) -> ScreenSettings {
        ScreenSettings {
            mode: self.screen_modes.get(id).cloned(),
            rotation: self.screen_rotations.get(id).cloned(),
            scale_percent: self.screen_scale_percents.get(id).cloned(),
            used: self.screen_uses.get(id).cloned(),
        }
    }

    /// The screens any of its settings names.
    pub fn screen_ids(&self) -> std::collections::BTreeSet<String> {
        let modes = self.screen_modes.iter().map(|(id, _)| id);
        let rotations = self.screen_rotations.iter().map(|(id, _)| id);
        let scales = self.screen_scale_percents.iter().map(|(id, _)| id);
        let uses = self.screen_uses.iter().map(|(id, _)| id);
        modes
            .chain(rotations)
            .chain(scales)
            .chain(uses)
            .cloned()
            .collect()
    }

    pub fn used(&self, id: &str) -> DisplayUse {
        self.screen(id).used.unwrap_or_default()
    }

    pub fn arrangement(&self) -> Arrangement {
        self.arrangement.clone().unwrap_or_default()
    }

    pub fn main_screen(&self) -> Option<String> {
        self.arrangement().main
    }

    pub fn mode(&self, id: &str) -> Option<DisplayMode> {
        self.screen(id).mode
    }

    pub fn rotation(&self, id: &str) -> Rotation {
        self.screen(id).rotation.unwrap_or_default()
    }

    pub fn screen_scale(&self, id: &str) -> Option<f32> {
        self.screen(id)
            .scale_percent
            .filter(|percent| *percent > 0)
            .map(|percent| percent as f32 / 100.0)
    }

    pub fn rotate_in_bar(&self) -> bool {
        self.rotate_in_bar.unwrap_or(false)
    }

    pub fn set_rotate_in_bar(shown: Option<bool>) -> Edit {
        Self::ROTATE_IN_BAR.set(ObjectId::ROOT, &shown).into()
    }

    pub fn keyboard_in_bar(&self) -> bool {
        self.keyboard_in_bar.unwrap_or(false)
    }

    pub fn set_keyboard_in_bar(shown: Option<bool>) -> Edit {
        Self::KEYBOARD_IN_BAR.set(ObjectId::ROOT, &shown).into()
    }

    pub fn screen_off(&self) -> ScreenOff {
        self.screen_off.unwrap_or(ScreenOff::DEFAULT)
    }

    pub fn lock_after(&self) -> LockAfter {
        self.lock_after.unwrap_or(LockAfter::DEFAULT)
    }

    pub fn lock_time(&self) -> Option<Duration> {
        self.lock_after().after(self.screen_off())
    }

    pub fn set_screen_off(screen_off: Option<ScreenOff>) -> Edit {
        Self::SCREEN_OFF.set(ObjectId::ROOT, &screen_off).into()
    }

    pub fn set_mode(&self, id: &str, mode: Option<DisplayMode>) -> Edit {
        Self::SCREEN_MODES
            .put(ObjectId::ROOT, &id.to_owned(), mode.as_ref())
            .into()
    }

    pub fn set_rotation(&self, id: &str, rotation: Option<Rotation>) -> Edit {
        Self::SCREEN_ROTATIONS
            .put(ObjectId::ROOT, &id.to_owned(), rotation.as_ref())
            .into()
    }

    pub fn set_screen_scale(&self, id: &str, scale_percent: Option<u32>) -> Edit {
        Self::SCREEN_SCALE_PERCENTS
            .put(ObjectId::ROOT, &id.to_owned(), scale_percent.as_ref())
            .into()
    }

    pub fn set_used(&self, id: &str, used: Option<DisplayUse>) -> Edit {
        Self::SCREEN_USES
            .put(ObjectId::ROOT, &id.to_owned(), used.as_ref())
            .into()
    }

    pub fn set_arrangement(arrangement: Option<Arrangement>) -> Edit {
        Self::ARRANGEMENT.set(ObjectId::ROOT, &arrangement).into()
    }
}

impl DisplaySettings {
    pub fn dock_layout(&self, id: &str) -> Option<Vec<u8>> {
        self.docks.get(id).cloned()
    }

    pub fn set_dock_layout(id: &str, layout: Option<Vec<u8>>) -> Edit {
        Self::DOCKS
            .put(ObjectId::ROOT, &id.to_owned(), layout.as_ref())
            .into()
    }

    pub fn dock_layout_setting(id: &str) -> Setting<Self, Vec<u8>> {
        let (read, write) = (id.to_owned(), id.to_owned());
        Setting::new(
            format!("dock.{id}"),
            "Dock layout",
            move |settings: &Self| settings.dock_layout(&read),
            move |_, layout| Self::set_dock_layout(&write, layout),
        )
        .only_on_this_device(true)
    }

    pub fn keyed_by_connector(id: &str) -> bool {
        !id.contains('|')
    }

    pub fn theme_setting() -> Setting<Self, ThemeKind> {
        Setting::field("theme", "Theme", Self::THEME, |settings| settings.theme)
            .with_default(Some(ThemeKind::default()))
    }

    pub fn motion_setting() -> Setting<Self, Motion> {
        Setting::field("motion", "Motion", Self::MOTION, |settings| settings.motion)
            .with_default(Some(Motion::default()))
    }

    pub fn glass(&self) -> GlassUse {
        self.glass.unwrap_or_default()
    }

    pub fn glass_setting() -> Setting<Self, GlassUse> {
        Setting::field("glass", "Glass", Self::GLASS, |settings| settings.glass)
            .with_default(Some(GlassUse::default()))
    }

    pub fn canvas_touch_setting() -> Setting<Self, CanvasTouch> {
        Setting::field(
            "canvas-touch",
            "Touch on canvases",
            Self::CANVAS_TOUCH,
            |settings| settings.canvas_touch,
        )
        .with_default(Some(CanvasTouch::default()))
        .only_on_this_device(true)
    }

    pub fn scale_setting() -> Setting<Self, u32> {
        Setting::field("scale", "Scale", Self::SCALE_PERCENT, |settings| {
            settings.scale_percent
        })
        .with_default(Some(Self::DEFAULT_SCALE))
    }

    pub fn text_size_setting() -> Setting<Self, u32> {
        Setting::field(
            "text-size",
            "Text size",
            Self::TEXT_SIZES,
            |settings| settings.text_points,
        )
    }

    pub fn keyboard_setting() -> Setting<Self, u32> {
        Setting::field(
            "keyboard-height",
            "On-screen keyboard height",
            Self::KEYBOARD_PERCENT,
            |settings| settings.keyboard_percent,
        )
        .with_default(Some(Self::DEFAULT_KEYBOARD_HEIGHT))
        .only_on_this_device(true)
    }

    pub fn rotate_in_bar_setting() -> Setting<Self, bool> {
        Setting::field(
            "rotate-in-bar",
            "The rotate button",
            Self::ROTATE_IN_BAR,
            |settings| settings.rotate_in_bar,
        )
        .with_default(Some(false))
    }

    pub fn keyboard_in_bar_setting() -> Setting<Self, bool> {
        Setting::field(
            "keyboard-in-bar",
            "The keyboard button",
            Self::KEYBOARD_IN_BAR,
            |settings| settings.keyboard_in_bar,
        )
        .with_default(Some(false))
    }

    pub fn screen_off_setting() -> Setting<Self, ScreenOff> {
        Setting::field("screen-off", "Screens off", Self::SCREEN_OFF, |settings| {
            settings.screen_off
        })
        .with_default(Some(ScreenOff::DEFAULT))
    }

    pub fn lock_after_setting() -> Setting<Self, LockAfter> {
        Setting::field("lock-after", "Lock", Self::LOCK_AFTER, |settings| {
            settings.lock_after
        })
        .with_default(Some(LockAfter::DEFAULT))
    }

    pub fn mode_setting(id: &str) -> Setting<Self, DisplayMode> {
        let (read, write) = (id.to_owned(), id.to_owned());
        Setting::new(
            format!("screen.{id}.mode"),
            "Resolution",
            move |settings: &Self| settings.mode(&read),
            move |own: &Self, mode| own.set_mode(&write, mode),
        )
        .only_on_this_device(Self::keyed_by_connector(id))
    }

    pub fn rotation_setting(id: &str) -> Setting<Self, Rotation> {
        let (read, write) = (id.to_owned(), id.to_owned());
        Setting::new(
            format!("screen.{id}.rotation"),
            "Rotation",
            move |settings: &Self| settings.screen(&read).rotation,
            move |own: &Self, rotation| own.set_rotation(&write, rotation),
        )
        .with_default(Some(Rotation::Normal))
        .only_on_this_device(Self::keyed_by_connector(id))
    }

    pub fn used_setting(id: &str) -> Setting<Self, DisplayUse> {
        let (read, write) = (id.to_owned(), id.to_owned());
        Setting::new(
            format!("screen.{id}.use"),
            "Use",
            move |settings: &Self| settings.screen(&read).used,
            move |own: &Self, used| own.set_used(&write, used),
        )
        .with_default(Some(DisplayUse::Desktop))
        .only_on_this_device(true)
    }

    pub fn arrangement_setting() -> Setting<Self, Arrangement> {
        Setting::field(
            "arrangement",
            "Arrangement",
            Self::ARRANGEMENT,
            |settings| settings.arrangement.clone(),
        )
        .only_on_this_device(true)
    }

    pub fn screen_scale_setting(id: &str) -> Setting<Self, u32> {
        let (read, write) = (id.to_owned(), id.to_owned());
        Setting::new(
            format!("screen.{id}.scale"),
            "Display scale",
            move |settings: &Self| settings.screen(&read).scale_percent,
            move |own: &Self, percent| own.set_screen_scale(&write, percent),
        )
        .only_on_this_device(Self::keyed_by_connector(id))
    }
}

impl Layered for DisplaySettings {
    const NAME: &'static str = "Display";

    fn over(&self, lower: &Self) -> Self {
        Self {
            theme: self.theme.or(lower.theme),
            scale_percent: self.scale_percent.or(lower.scale_percent),
            screen_modes: union(&self.screen_modes, &lower.screen_modes),
            screen_rotations: union(&self.screen_rotations, &lower.screen_rotations),
            screen_scale_percents: union(&self.screen_scale_percents, &lower.screen_scale_percents),
            screen_uses: union(&self.screen_uses, &lower.screen_uses),
            rotate_in_bar: self.rotate_in_bar.or(lower.rotate_in_bar),
            screen_off: self.screen_off.or(lower.screen_off),
            lock_after: self.lock_after.or(lower.lock_after),
            motion: self.motion.or(lower.motion),
            glass: self.glass.or(lower.glass),
            canvas_touch: self.canvas_touch.or(lower.canvas_touch),
            keyboard_percent: self.keyboard_percent.or(lower.keyboard_percent),
            docks: union(&self.docks, &lower.docks),
            keyboard_in_bar: self.keyboard_in_bar.or(lower.keyboard_in_bar),
            arrangement: self.arrangement.clone().or(lower.arrangement.clone()),
            text_points: self.text_points.or(lower.text_points),
        }
    }
}

impl Root for DisplaySettings {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6469_7370_6c61_792d_7365_7474_696e_6773);
}

pub type DisplaySettingsContent = Document<DisplaySettings>;
