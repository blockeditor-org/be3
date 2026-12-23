use accesskit::Role;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::ButtonHandle;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::ICON_CHEVRON_DOWN;
use beui_view::types::{Align, Direction, Image, Justify, TextAlign};

use super::{ButtonContent, ButtonRole, ButtonSize};
use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::text::{Icon, Text};
use crate::tokens::{CornerSet, Padding, Size, Space, Stroke};
use crate::tooltip::Tooltip;

const INSET: Space = Space::Xs2;
const DIVIDER_INSET: Space = Space::Sm;
const DIVIDER_ON_ACCENT_OPACITY: f32 = 0.43;

/// The frame a button shares with the arrow that opens its menu or popover.
#[component]
pub(super) fn SplitFrame(
    label: Prop<String>,
    role: Memo<ButtonRole>,
    size: ButtonSize,
    disabled: Memo<bool>,
    wide: Memo<bool>,
    main: NodeId,
    arrow: NodeId,
) -> NodeId {
    component_accessibility(unstyled::labelled_node(Role::Group, None, label));
    let fill = create_memo(move || role.get().fill(disabled.get(), false, false));
    let border =
        create_memo(move || (role.get() == ButtonRole::Secondary).then_some(Border::DEFAULT));
    let grow = create_memo(move || if wide.get() { 1.0 } else { 0.0 });
    view! {
        <Frame
            fill={fill}
            border={border}
            radius=Radius::Md
            padding=INSET
            height={size.height(false)}
        >
            <List direction=Direction::Horizontal spacing=Space::None>
                <ListItem grow={grow}>{main}</ListItem>
                {arrow}
            </List>
        </Frame>
    }
}

#[component]
pub(super) fn MainFace(
    handle: ButtonHandle,
    role: Memo<ButtonRole>,
    size: ButtonSize,
    pressed: Prop<bool>,
    busy: Memo<bool>,
    wide: Memo<bool>,
    image: Prop<Option<Image>>,
    placeholder: Prop<bool>,
    leading: Option<Child>,
) -> NodeId {
    let justify = create_memo(move || match wide.get() {
        true => Justify::Center,
        false => Justify::Start,
    });
    let (padding, _, vertical) = size.split_padding();
    view! {
        <Tooltip label={handle.tooltip}>
            <HalfFace
                handle
                role
                held=pressed
                side=Side::Leading
                padding={Padding::symmetric(padding, vertical)}
            >
                <ButtonContent
                    handle
                    role
                    text={size.text()}
                    image
                    busy={busy}
                    justify={justify}
                    placeholder
                    leading
                />
            </HalfFace>
        </Tooltip>
    }
}

#[component]
pub(super) fn ArrowFace(handle: ButtonHandle, role: Memo<ButtonRole>, size: ButtonSize) -> NodeId {
    let (_, padding, vertical) = size.split_padding();
    let ButtonHandle {
        disabled, tooltip, ..
    } = handle;
    let held = create_memo(move || handle.is_open());
    let ink = create_memo(move || role.get().label(disabled.get()));
    let on_accent = create_memo(move || role.get() == ButtonRole::Primary && !disabled.get());
    let divider = create_memo(move || match on_accent.get() {
        true => ColorRole::OnAccent,
        false => ColorRole::Border,
    });
    let divider_opacity = create_memo(move || match on_accent.get() {
        true => DIVIDER_ON_ACCENT_OPACITY,
        false => 1.0,
    });
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <Frame padding={Padding::vertical(DIVIDER_INSET)}>
                <Frame
                    width={Size::Custom(Stroke::Hairline.px())}
                    fill={divider}
                    opacity={divider_opacity}
                />
            </Frame>
            <Tooltip label={tooltip}>
                <HalfFace
                    handle
                    role
                    held
                    side=Side::Trailing
                    padding={Padding::symmetric(padding, vertical)}
                >
                    <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                        <Text size={size.text()} color={ink} align=TextAlign::Center>
                            <Icon glyph=ICON_CHEVRON_DOWN />
                        </Text>
                    </List>
                </HalfFace>
            </Tooltip>
        </List>
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Leading,
    Trailing,
}

impl Side {
    fn corners(self) -> CornerSet {
        match self {
            Side::Leading => CornerSet::LEFT,
            Side::Trailing => CornerSet::RIGHT,
        }
    }
}

#[component]
fn HalfFace(
    handle: ButtonHandle,
    role: Memo<ButtonRole>,
    held: Prop<bool>,
    side: Side,
    padding: Padding,
    children: Child,
) -> NodeId {
    let ButtonHandle {
        hovered,
        active,
        focused,
        disabled,
        ..
    } = handle;
    let fill = create_memo(move || {
        let (hovered, held) = (hovered.get(), active.get() || held.get());
        match !disabled.get() && (hovered || held) {
            true => role.get().fill(false, hovered, held),
            false => ColorRole::None,
        }
    });
    view! {
        <Frame
            focus={focused}
            focus_offset=Stroke::Focus
            radius=Radius::Md
            corners={side.corners()}
        >
            <Frame fill={fill} radius=Radius::Sm corners={side.corners()} padding>{children}</Frame>
        </Frame>
    }
}
