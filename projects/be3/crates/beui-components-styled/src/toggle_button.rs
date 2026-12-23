use crate::Action;
use crate::frame::{Border, ColorRole, Frame, Radius};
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
    let padding = create_memo(move || match icon_only.get() {
        true => Padding::all(Space::Md),
        false => Padding::symmetric(Space::Lg, Space::Md),
    });
    let text_color = create_memo(move || match disabled.get() {
        true => TextColor::Muted,
        false => TextColor::Default,
    });
    let quiet = Place::here().quiet();
    let fill_color = create_memo(move || match (quiet, fill_for(checked.get(), hovered.get())) {
        (true, ColorRole::Surface) => ColorRole::None,
        (_, fill) => fill,
    });
    let border = create_memo(move || {
        (!quiet || checked.get()).then_some(Border::new(match checked.get() {
            true => ColorRole::Accent,
            false => ColorRole::Border,
        }))
    });

    view! {
        <Tooltip label={tooltip}>
            <FocusRing focused offset=Stroke::Focus>
                <Frame fill={fill_color} border={border} radius=Radius::Md padding={padding}>
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                        <Show value={move || glyph.with(Option::is_some)}>
                            <Text color={text_color} align=TextAlign::Center>
                                <Icon glyph={glyph} />
                            </Text>
                        </Show>
                        <Show value={move || !icon_only.get()}>
                            <Text overflow=Overflow::Ellipsis color={text_color}>{label}</Text>
                        </Show>
                    </List>
                </Frame>
            </FocusRing>
        </Tooltip>
    }
}

fn fill_for(pressed: bool, hovered: bool) -> ColorRole {
    if pressed {
        ColorRole::AccentSoft
    } else if hovered {
        ColorRole::State(StateShade::Hover)
    } else {
        ColorRole::Surface
    }
}
