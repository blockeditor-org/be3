use beui_components_unstyled::steps_back;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

use beui_view::types::Direction;
use beui_view::types::icons::ICON_ARROW_LEFT;

use crate::button::Button;
use crate::place::{AtPlace, Place};

/// The button at the head of a page that leads back to the one before it, `label` naming that.
/// While it shows, the system's back does what it does, unless told otherwise. A page in a `BackSlide` declares its back
/// there, so a button on that is a plain `Button`.
#[component]
pub fn BackButton(
    label: Prop<String>,
    /// Whether the system's back does what it does.
    #[prop(default = true)]
    takes_back: Prop<bool>,
    on_click: Callback<()>,
) -> NodeId {
    steps_back(takes_back, on_click);
    view! {
        <AtPlace place={Place::Bar(Direction::Horizontal)}>||
            <Button icon_only=true glyph=ICON_ARROW_LEFT label on_click={on_click} />
        </AtPlace>
    }
}
