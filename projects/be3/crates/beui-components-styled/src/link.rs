use crate::frame::{Frame, Radius};
use crate::state_shade::StateShade;
use beui_view::types::icons::Glyph;

use crate::focus_ring::FocusRing;
use crate::text::{Icon, Text, TextColor, TextSize};
use crate::tokens::{Length, Size, Stroke};
use beui_components_unstyled as unstyled;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Align2};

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

/// A few words that do something, where a button would be more than it is (a line's "Send again"):
/// a [`Link`] to look at, which goes nowhere.
#[component]
pub fn TextButton(
    label: Prop<String>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = TextSize::Body)] size: Prop<TextSize>,
    on_click: Callback<()>,
) -> NodeId {
    view! {
        <unstyled::Button
            label
            glyph
            disabled
            on_click={on_click}
        >|handle: unstyled::ButtonHandle| {
            let handle = unstyled::LinkHandle {
                hovered: handle.hovered,
                active: handle.active,
                focused: handle.focused,
                disabled: handle.disabled,
                label: handle.label,
                glyph: handle.glyph,
            };
            view! {
                // With a finger's reach above and below it, as much as one is given to tap.
                <Frame
                    height=Length::AtLeast(Size::Md)
                    align={Align2::new(Align::Start, Align::Center)}
                >
                    <LinkFace handle size />
                </Frame>
            }
        }</unstyled::Button>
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

fn text_color(disabled: bool, hovered: bool, active: bool) -> TextColor {
    if disabled {
        return TextColor::Muted;
    }
    match (hovered, active) {
        (_, true) => TextColor::State(StateShade::AccentActive),
        (true, false) => TextColor::State(StateShade::AccentHover),
        (false, false) => TextColor::Accent,
    }
}
