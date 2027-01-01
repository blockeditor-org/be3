use accesskit::{Node, Role};
use beui_components_unstyled::{Toggle, ToggleHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::Glyph;
use beui_view::types::{Align, Align2, Direction, Overflow, TextAlign};

use crate::focus_ring::FocusRing;
use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::state_shade::StateShade;
use crate::text::{Icon, Text, TextSize};
use crate::tokens::{Length, Padding, Size, Space, Stroke};

const PADDING: Padding = Padding::symmetric(Space::Md, Space::Xs2);

/// A word or two that say something of what they stand on, after the mark its `children` show, if
/// anything.
#[component]
pub fn Chip(label: Prop<String>, children: Children<ListItem>) -> NodeId {
    let label_text = label.memo();
    view! {
        <Frame fill=ColorRole::Control radius=Radius::Row padding=PADDING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                {children}
                <ListItem shrink=1.0>
                    <Text overflow=Overflow::Ellipsis size=TextSize::Small align=TextAlign::Center>
                        {label_text}
                    </Text>
                </ListItem>
            </List>
        </Frame>
    }
}

/// A [`Chip`] that is on or off, by a press: a mark several people leave, with its count. One that
/// is on has the accent's edge.
#[component]
pub fn ToggleChip(
    label: Prop<String>,
    glyph: Prop<Option<Glyph>>,
    pressed: Binding<bool>,
    /// What assistive technology hears, when the label alone would not say it (a count
    /// beside an icon); its role should be `Role::Button`.
    accessibility: Option<Prop<Node>>,
) -> NodeId {
    let accessibility = accessibility.unwrap_or_else(|| Prop::Static(Node::new(Role::Button)));
    view! {
        <Toggle
            checked={pressed}
            label
            glyph
            role=Role::Button
            accessibility={accessibility}
        >|handle: ToggleHandle| {
            let ToggleHandle {
                checked,
                hovered,
                focused,
                label,
                glyph,
                ..
            } = handle;
            let fill = move || match (checked.get(), hovered.get()) {
                (true, _) => ColorRole::AccentSoft,
                (false, true) => ColorRole::State(StateShade::Hover),
                (false, false) => ColorRole::Control,
            };
            view! {
                <FocusRing focused radius=Radius::Row offset=Stroke::Focus>
                    <Frame
                        height=Length::AtLeast(Size::Md)
                        align={Align2::CENTER}
                        fill={fill}
                        border={move || checked.get().then(|| Border::new(ColorRole::Accent))}
                        radius=Radius::Row
                        padding=PADDING
                    >
                        <Text size=TextSize::Detail align=TextAlign::Center>
                            <Icon glyph={glyph} />
                            {label}
                        </Text>
                    </Frame>
                </FocusRing>
            }
        }</Toggle>
    }
}
