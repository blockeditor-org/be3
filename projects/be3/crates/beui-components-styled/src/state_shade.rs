use beui_view::reactive::Get;
use beui_view::types::Color;

use crate::theme::ThemeStore;

/// The shades of a control that is hovered or pressed. `beui::styled` leaves this module out: an
/// app has a component that has the state, or a role that says what a thing is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum StateShade {
    Hover,
    Pressed,
    AccentHover,
    AccentActive,
    AccentSoftHover,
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
            StateShade::Hover => theme.hover.get(),
            StateShade::Pressed => theme.pressed.get(),
            StateShade::AccentHover => theme.accent_hover.get(),
            StateShade::AccentActive => theme.accent_active.get(),
            StateShade::AccentSoftHover => theme.accent_soft_hover.get(),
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
            StateShade::Hover => "hover",
            StateShade::Pressed => "pressed",
            StateShade::AccentHover => "accent hover",
            StateShade::AccentActive => "accent active",
            StateShade::AccentSoftHover => "accent soft hover",
            StateShade::PickedHover => "picked hover",
            StateShade::DangerFillHover => "danger fill hover",
            StateShade::DangerFillActive => "danger fill active",
            StateShade::ScrollThumbHover => "scroll thumb hover",
            StateShade::ScrollThumbActive => "scroll thumb active",
            StateShade::TrackHover => "track hover",
        }
    }
}
