use crate::frame::{ColorRole, Radius};
use crate::theme::use_theme;
use beui_view::primitives;
use beui_view::reactive::*;

/// How strongly a [`Backdrop`] dims what it covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scrim {
    Soft,
    Dim,
    Strong,
    Opaque,
}

impl Scrim {
    fn role(self) -> ColorRole {
        match self {
            Scrim::Soft => ColorRole::ScrimSoft,
            Scrim::Dim => ColorRole::Scrim,
            Scrim::Strong => ColorRole::ScrimStrong,
            Scrim::Opaque => ColorRole::Background,
        }
    }
}

/// The theme's scrim over what the overlay, window, modal or sheet it is placed in covers,
/// around what that shows.
#[component]
pub fn Backdrop(
    #[prop(default = Scrim::Dim)] scrim: Scrim,
    /// The corners of what it covers.
    #[prop(default = Radius::None)]
    radius: Prop<Radius>,
    /// How far what it is the scrim of is in, for one fading with it.
    #[prop(default = 1.0)]
    presence: Prop<f32>,
    children: Child,
) -> NodeId {
    let theme = use_theme();
    let color = create_memo(move || scrim.role().resolve(&theme));
    view! {
        <primitives::Backdrop
            color={move || color.get().scale_alpha(presence.get())}
            radius={move || radius.get().px()}
        >
            {children}
        </primitives::Backdrop>
    }
}
