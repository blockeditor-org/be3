use beui_view::reactive::Get;
use beui_view::types::Color;

use crate::theme::ThemeStore;

/// The shades of a control by the state it is in. `beui::styled` leaves this module out: an
/// app has a component that has the state, or a role that says what a thing is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum StateShade {
    /// At rest, told by the border around it: the colour of the panels of a page.
    Outlined,
    /// Not to be used, in a border: no other than the panel it is on.
    Unavailable,
    Hover,
    Pressed,
    AccentHover,
    AccentActive,
    AccentFillHover,
    AccentFillActive,
    PickedHover,
    DangerFillHover,
    DangerFillActive,
    ScrollThumbHover,
    ScrollThumbActive,
    TrackHover,
}

impl StateShade {
    pub(crate) fn resolve(self, theme: &ThemeStore) -> Color {
        match self {
            StateShade::Outlined | StateShade::Unavailable => theme.surface.get(),
            StateShade::Hover => theme.hover.get(),
            StateShade::Pressed => theme.pressed.get(),
            StateShade::AccentHover => theme.accent_hover.get(),
            StateShade::AccentActive => theme.accent_active.get(),
            StateShade::AccentFillHover => theme.accent_fill_hover.get(),
            StateShade::AccentFillActive => theme.accent_fill_active.get(),
            StateShade::PickedHover => theme.picked_hover.get(),
            StateShade::DangerFillHover => theme.danger_fill_hover.get(),
            StateShade::DangerFillActive => theme.danger_fill_active.get(),
            StateShade::ScrollThumbHover => theme.scroll_thumb_hover.get(),
            StateShade::ScrollThumbActive => theme.scroll_thumb_active.get(),
            StateShade::TrackHover => theme.track_hover.get(),
        }
    }

    pub(crate) const fn name(self) -> &'static str {
        match self {
            StateShade::Outlined => "outlined",
            StateShade::Unavailable => "unavailable",
            StateShade::Hover => "hover",
            StateShade::Pressed => "pressed",
            StateShade::AccentHover => "accent hover",
            StateShade::AccentActive => "accent active",
            StateShade::AccentFillHover => "accent fill hover",
            StateShade::AccentFillActive => "accent fill active",
            StateShade::PickedHover => "picked hover",
            StateShade::DangerFillHover => "danger fill hover",
            StateShade::DangerFillActive => "danger fill active",
            StateShade::ScrollThumbHover => "scroll thumb hover",
            StateShade::ScrollThumbActive => "scroll thumb active",
            StateShade::TrackHover => "track hover",
        }
    }
}
