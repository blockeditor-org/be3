use crate::Action;
use crate::frame::{Border, ColorRole, Frame};
use crate::state_shade::StateShade;
use accesskit::{Node, Role};
use beui_view::types::icons::Glyph;

use crate::focus_ring::FocusRing;
use crate::text::{Icon, Text, TextColor};
use crate::tooltip::Tooltip;
use beui_components_unstyled::{Toggle, ToggleHandle};
use beui_view::reactive::NodeId;
use beui_view::types::{Overflow, TextAlign};

use crate::list::List;
use crate::place::Place;
use crate::tokens::{Padding, Space, Stroke};
use beui_view::reactive::*;
use beui_view::types::{Align, Direction};

#[component]
pub fn ToggleButton(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::ToggleApi>,

    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] pressed: Binding<bool>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = false)] icon_only: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    action: Option<Action>,
    /// What assistive technology hears, when the label alone would not say it (a count
    /// beside an icon); its role should be `Role::Button`.
    accessibility: Option<Prop<Node>>,
) -> NodeId {
    let accessibility = accessibility.unwrap_or_else(|| Prop::Static(Node::new(Role::Button)));
    view! {
        <Toggle
            api
            checked={pressed}
            label
            glyph
            icon_only
            role=Role::Button
            action
            disabled
            accessibility={accessibility}
        >|handle: ToggleHandle|
            <ToggleButtonFace handle />
        </Toggle>
    }
}

#[component]
fn ToggleButtonFace(handle: ToggleHandle) -> NodeId {
    let ToggleHandle {
        checked,
        hovered,
        focused,
        disabled,
        label,
        glyph,
        icon_only,
        tooltip,
        ..
    } = handle;
    let place = Place::here();
    let padding = create_memo(move || match (place, icon_only.get()) {
        (Place::Page, false) => Padding::symmetric(Space::Lg, Space::Md),
        (place, icon_only) => place.padding(icon_only),
    });
    let width = create_memo(move || place.width(icon_only.get()));
    let height = create_memo(move || place.height(icon_only.get()));
    let text_color = create_memo(move || match disabled.get() {
        true => TextColor::Muted,
        false => TextColor::Default,
    });
    let fill_color = create_memo(move || fill_for(place, checked.get(), hovered.get()));
    let border = create_memo(move || match (checked.get(), place.plain()) {
        (true, _) => Some(Border::new(ColorRole::Accent)),
        (false, true) => None,
        (false, false) => Some(Border::DEFAULT),
    });

    view! {
        <Tooltip label={tooltip}>
            <FocusRing focused offset=Stroke::Focus>
                <Frame
                    fill={fill_color}
                    border={border}
                    radius={place.radius()}
                    width={width}
                    height={height}
                    align={place.align()}
                    padding={padding}
                >
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                        <Show value={move || glyph.with(Option::is_some)}>
                            <Text size={place.text()} color={text_color} align=TextAlign::Center>
                                <Icon glyph={glyph} />
                            </Text>
                        </Show>
                        <Show value={move || !icon_only.get()}>
                            <Text
                                size={place.text()}
                                overflow=Overflow::Ellipsis
                                color={text_color}
                            >
                                {label}
                            </Text>
                        </Show>
                    </List>
                </Frame>
            </FocusRing>
        </Tooltip>
    }
}

fn fill_for(place: Place, pressed: bool, hovered: bool) -> ColorRole {
    if pressed {
        ColorRole::AccentSoft
    } else if hovered {
        ColorRole::State(StateShade::Hover)
    } else if place.plain() {
        ColorRole::None
    } else {
        ColorRole::Surface
    }
}
