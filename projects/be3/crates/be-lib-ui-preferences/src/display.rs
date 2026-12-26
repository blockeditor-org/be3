pub use crate::types::{DisplayMode, DisplayUse, Rotation};

/// How long nobody uses a session before its displays turn off and it locks where nothing says
/// otherwise, in minutes: the display settings' default, and what a root goes by until it has
/// read them.
pub const DEFAULT_IDLE_MINUTES: u32 = 10;

/// How large a session's windows are drawn, and how much of a window's height its on-screen
/// keyboard takes, where nothing says otherwise, in percent.
pub const DEFAULT_SCALE_PERCENT: u32 = 100;
pub const DEFAULT_KEYBOARD_PERCENT: u32 = 35;

impl Rotation {
    pub const ALL: [Self; 4] = [
        Self::Normal,
        Self::Clockwise90,
        Self::Clockwise180,
        Self::Clockwise270,
    ];

    pub fn degrees(self) -> u32 {
        match self {
            Self::Normal => 0,
            Self::Clockwise90 => 90,
            Self::Clockwise180 => 180,
            Self::Clockwise270 => 270,
        }
    }

    pub fn sideways(self) -> bool {
        matches!(self, Self::Clockwise90 | Self::Clockwise270)
    }
}
