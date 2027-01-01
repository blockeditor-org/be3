use crate::frame::Radius;
use crate::state_shade::StateShade;
use beui_view::types::icons::Glyph;

use crate::focus_ring::FocusRing;
use crate::text::{Icon, Text, TextColor, TextSize};
use crate::tokens::Stroke;
use beui_components_unstyled as unstyled;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

#[component]
pub fn Link(
    label: Prop<String>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = TextSize::Body)] size: Prop<TextSize>,
    #[prop(default = None)] href: Prop<Option<String>>,
    on_click: Callback<()>,
) -> NodeId {
    view! {
        <unstyled::Link label glyph disabled href on_click={on_click}>|handle|
            <LinkFace handle size />
        </unstyled::Link>
    }
}

#[component]
fn LinkFace(handle: unstyled::LinkHandle, size: Prop<TextSize>) -> NodeId {
    let unstyled::LinkHandle {
        hovered,
        active,
        focused,
        disabled,
        label,
        glyph,
    } = handle;
    let color = create_memo(move || text_color(disabled.get(), hovered.get(), active.get()));
    let underlined = create_memo(move || hovered.get() || focused.get());
    view! {
        <FocusRing focused radius=Radius::Mark offset=Stroke::Focus>
            <Text size color underline={underlined}>
                <Icon glyph={glyph} />
                {label}
            </Text>
        </FocusRing>
    }
}

pub(crate) fn text_color(disabled: bool, hovered: bool, active: bool) -> TextColor {
    if disabled {
        return TextColor::Muted;
    }
    match (hovered, active) {
        (_, true) => TextColor::State(StateShade::AccentActive),
        (true, false) => TextColor::State(StateShade::AccentHover),
        (false, false) => TextColor::Accent,
    }
}
