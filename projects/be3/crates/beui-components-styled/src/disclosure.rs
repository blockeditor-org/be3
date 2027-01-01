use crate::frame::{ColorRole, Frame, Radius};
use crate::state_shade::StateShade;
use beui_view::types::icons::Glyph;

use crate::list::List;
use crate::text::{Icon, Text, TextColor, TextSize, Weight};
use crate::theme::use_tap_height;
use crate::tokens::{Padding, Space, Stroke};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::DisclosureTriggerHandle;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::{ICON_CHEVRON_DOWN, ICON_CHEVRON_UP};
use beui_view::types::{Align, Align2, Direction};
use beui_view::types::{Overflow, TextAlign};

const SPACING: Space = Space::Md;
const PADDING_HORIZONTAL: Space = Space::Md;
const PADDING_VERTICAL: Space = Space::Sm;

/// A header that shows or hides what it holds. `size` is the title's, smaller
/// for options inside a form; `detail`, muted after the title, says what the
/// closed content holds.
#[component]
pub fn Disclosure(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::DisclosureApi>,
    title: Prop<String>,
    #[prop(default = String::new())] detail: Prop<String>,
    #[prop(default = TextSize::Name)] size: TextSize,
    open: Binding<bool>,
    children: Child,
) -> NodeId {
    let title_text = title.memo();
    let detail = detail.memo();
    view! {
        <unstyled::Disclosure api open>||
            <List spacing=Space::None>
                <unstyled::DisclosureTrigger>|handle: DisclosureTriggerHandle|
                    <DisclosureHeader handle title={title_text} detail size />
                </unstyled::DisclosureTrigger>
                <unstyled::DisclosureContent>
                    <Frame padding={Padding::horizontal(PADDING_HORIZONTAL).top(SPACING)}>
                        {children}
                    </Frame>
                </unstyled::DisclosureContent>
            </List>
        </unstyled::Disclosure>
    }
}

#[component]
fn DisclosureHeader(
    handle: DisclosureTriggerHandle,
    title: Memo<String>,
    detail: Memo<String>,
    size: TextSize,
) -> NodeId {
    let DisclosureTriggerHandle {
        hovered,
        open,
        focused,
        ..
    } = handle;
    let marker_glyph = create_memo(move || glyph(open.get()).to_owned());
    let marker_color = TextColor::Muted;
    let title_color = TextColor::Default;
    view! {
        <Frame
            fill={move || header_fill(hovered.get())}
            focus={focused}
            focus_offset=Stroke::Focus
            radius=Radius::Row
            height={use_tap_height()}
            align={Align2::new(Align::Stretch, Align::Center)}
            padding={Padding::symmetric(PADDING_HORIZONTAL, PADDING_VERTICAL)}
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                <ListItem grow=1.0>
                    <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                        <Text
                            size={size}
                            weight=Weight::Medium
                            color={title_color}
                            align=TextAlign::Start
                        >
                            {title}
                        </Text>
                        <Show value={move || !detail.with(String::is_empty)}>
                            <ListItem grow=1.0>
                                <Text
                                    overflow=Overflow::Ellipsis
                                    size=TextSize::Detail
                                    color=TextColor::Muted
                                    align=TextAlign::Start
                                >
                                    {detail}
                                </Text>
                            </ListItem>
                        </Show>
                    </List>
                </ListItem>
                <Text size=TextSize::Small color={marker_color} align=TextAlign::Center>
                    <Icon glyph={marker_glyph} />
                </Text>
            </List>
        </Frame>
    }
}

fn glyph(open: bool) -> Glyph {
    if open {
        ICON_CHEVRON_UP
    } else {
        ICON_CHEVRON_DOWN
    }
}

fn header_fill(hovered: bool) -> ColorRole {
    if hovered {
        ColorRole::State(StateShade::Hover)
    } else {
        ColorRole::None
    }
}
