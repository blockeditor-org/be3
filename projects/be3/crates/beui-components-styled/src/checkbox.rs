use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::state_shade::StateShade;
use beui_view::types::Overflow;
use beui_view::types::icons::ICON_CHECK;

use crate::focus_ring::FocusRing;
use beui_view::types::TextAlign;

use crate::list::List;
use crate::text::{Icon, Text, TextColor, TextSize};
use crate::theme::use_tap_height;
use crate::tokens::{Length, Size, Space, Stroke};
use beui_components_unstyled::{Toggle, ToggleHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Align2, Direction};

/// Its box and the text its tick is the icon of, beside text of `DRAWN_FOR`: they grow with the text, and what is
/// drawn on a canvas keeps its size whatever the usual text size is.
const BOX_SIZE: f32 = 18.0;
const TICK_SIZE: f32 = 12.0;
const DRAWN_FOR: f32 = 14.0;
const SPACING: Space = Space::Md;

#[component]
pub fn Checkbox(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::ToggleApi>,

    #[prop(default = String::new())] label: Prop<String>,
    checked: Binding<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = true)] tab_stop: Prop<bool>,
    #[prop(default = TextSize::Base)] size: Prop<TextSize>,
    #[prop(default = String::new())] name: Prop<String>,
) -> NodeId {
    view! {
        <Toggle api checked label disabled name tab_stop>|handle: ToggleHandle|
            <CheckboxFace handle size />
        </Toggle>
    }
}

#[component]
fn CheckboxFace(handle: ToggleHandle, size: Prop<TextSize>) -> NodeId {
    let ToggleHandle {
        checked,
        hovered,
        focused,
        disabled,
        label,
        ..
    } = handle;
    let text_scale = use_text_scale();
    let scale = create_memo(move || size.get().at(text_scale.get()) / DRAWN_FOR);
    // Beside text of a size of its own it is part of what is written, as tall as that is.
    let tap = use_tap_height();
    let height = create_memo(move || match size.get() {
        TextSize::Custom(_) => Length::INTRINSIC,
        _ => tap.get(),
    });
    let side = create_memo(move || Size::Custom(BOX_SIZE * scale.get()));
    let tick = create_memo(move || TextSize::Custom(TICK_SIZE * scale.get()));
    // The box of one that can't be changed is pale.
    let tick_color = create_memo(move || match disabled.get() {
        true => TextColor::Muted,
        false => TextColor::OnAccent,
    });
    let fill_color = create_memo(move || box_fill(disabled.get(), checked.get(), hovered.get()));
    let border = create_memo(move || (!checked.get()).then_some(Border::DEFAULT));
    let label_color = create_memo(move || match disabled.get() {
        true => TextColor::Muted,
        false => TextColor::Default,
    });

    view! {
        <Frame height align={Align2::new(Align::Stretch, Align::Center)}>
            <FocusRing focused offset=Stroke::Focus>
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <Frame
                        width=side
                        height=side
                        fill={fill_color}
                        border={border}
                        radius=Radius::Sm
                        align=Align::Center
                    >
                        <Show
                            value={checked}
                            fallback={|| view! {
                                <Frame />
                            }}
                        >
                            <Text size=tick color=tick_color align=TextAlign::Center>
                                <Icon glyph=ICON_CHECK />
                            </Text>
                        </Show>
                    </Frame>
                    <Show value={move || !label.with(String::is_empty)}>
                        <ListItem grow=1.0>
                            <Text
                                overflow=Overflow::Ellipsis
                                color={label_color}
                                align=TextAlign::Start
                            >
                                {label}
                            </Text>
                        </ListItem>
                    </Show>
                </List>
            </FocusRing>
        </Frame>
    }
}

fn box_fill(disabled: bool, checked: bool, hovered: bool) -> ColorRole {
    if disabled {
        return match checked {
            true => ColorRole::AccentSoft,
            false => ColorRole::Surface,
        };
    }
    match (checked, hovered) {
        (true, false) => ColorRole::Accent,
        (true, true) => ColorRole::State(StateShade::AccentHover),
        (false, false) => ColorRole::Control,
        (false, true) => ColorRole::State(StateShade::Pressed),
    }
}
