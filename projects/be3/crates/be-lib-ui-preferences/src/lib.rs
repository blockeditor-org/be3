/// The preferences and the display and pointer settings that beui, the app
/// protocol and the display and input settings blocks share. The Rust in
/// `be-lib-ui-preferences` is generated from this, so these shapes are what every
/// program serializes. None of them is frozen (projects/be3/guides/frozen_formats.md), so a
/// shape may change like any other.
pub mod types {
    use be_wasm_schema::Schema;

    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct DisplayMode {
        pub width: u32,
        pub height: u32,
        pub refresh_millihertz: u32,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Rotation {
        #[default]
        Normal,
        Clockwise90,
        Clockwise180,
        Clockwise270,
    }

    /// What a display is used for: a part of the desktop, showing what the display it names
    /// shows, or dark.
    #[derive(Clone, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DisplayUse {
        #[default]
        #[schema(default)]
        Desktop,
        Mirror(String),
        Off,
    }

    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct InputDevice {
        pub name: String,
        pub vendor: u32,
        pub product: u32,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PointerSettings {
        pub speed: Option<crate::pointer::PointerSpeed>,
        pub tap_to_click: Option<bool>,
        pub natural_scroll: Option<bool>,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ThemeKind {
        #[default]
        Dark,
        OledDark,
        Light,
        EPaper,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Motion {
        #[default]
        Animated,
        Instant,
    }

    /// Whether window frames, bars and menus are drawn as glass, where the host can draw it.
    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum GlassUse {
        /// On hardware that draws it quickly.
        #[default]
        Automatic,
        On,
        Off,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum CanvasTouch {
        #[default]
        On,
        Off,
    }

    /// How finely the device's main pointer points, as its platform says and CSS's
    /// `pointer: coarse` does. It is the device's, not what was last pressed with: nothing is
    /// laid out anew as someone with both reaches for the screen.
    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum MainPointer {
        /// A mouse or a touchpad.
        #[default]
        Fine,
        /// A finger, which needs more room to press.
        Coarse,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct Preferences {
        pub theme: ThemeKind,
        pub motion: Motion,
        pub canvas_touch: CanvasTouch,
        /// What text is shown at, whoever said so.
        pub text_scale: crate::text_scale::TextScale,
        pub pointer: MainPointer,
    }

    /// Read with every field defaulted, as a settings block saved it.
    #[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct PreferenceLayer {
        pub theme: Option<ThemeKind>,
        pub motion: Option<Motion>,
        pub canvas_touch: Option<CanvasTouch>,
        /// How much larger than usual the person has their system show text (Android's font size,
        /// GNOME's large text, Windows' text size).
        pub system_text: Option<crate::text_scale::TextScale>,
        pub pointer: Option<MainPointer>,
        /// The size chosen for text, whatever the system and the pointer would have it at.
        pub chosen_text: Option<crate::text_scale::TextScale>,
    }
}

pub mod display;
pub mod pointer;
pub mod preferences;
pub mod text_scale;

pub use display::{
    DEFAULT_IDLE_MINUTES, DEFAULT_KEYBOARD_PERCENT, DEFAULT_SCALE_PERCENT, DisplayMode, DisplayUse,
    Rotation,
};
pub use pointer::{
    InputDevice, MAX_POINTER_SPEED, MIN_POINTER_SPEED, PointerSetting, PointerSettings,
    PointerSpeed,
};
pub use preferences::{
    CanvasTouch, GlassUse, MainPointer, Motion, PreferenceLayer, Preferences, ThemeKind,
};
pub use text_scale::TextScale;
