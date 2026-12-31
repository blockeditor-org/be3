use accesskit::Role;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::ButtonHandle;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::ICON_CHEVRON_DOWN;
use beui_view::types::{Align, Align2, Direction, Image, Justify, TextAlign};

use super::{ButtonContent, ButtonRole};
use crate::frame::{ColorRole, Frame, Radius};
use crate::list::List;
use crate::material::unavailable;
use crate::place::{Place, Placed};
use crate::text::{Icon, Text};
use crate::tokens::{CornerSet, Length, Padding, Size, Space, Stroke};
use crate::tooltip::Tooltip;

const INSET: Space = Space::Xs2;
const DIVIDER_INSET: Space = Space::Sm;
const DIVIDER_ON_ACCENT_OPACITY: f32 = 0.43;

/// The frame a button shares with the arrow that opens its menu or popover.
#[component]
pub(super) fn SplitFrame(
    label: Prop<String>,
    role: Memo<ButtonRole>,
    place: Placed,
    disabled: Memo<bool>,
    wide: Memo<bool>,
    main: NodeId,
    arrow: NodeId,
) -> NodeId {
    component_accessibility(unstyled::labelled_node(Role::Group, None, label));
    let fill = create_memo(move || role.get().fill(place.get(), disabled.get(), false, false));
    let border = create_memo(move || role.get().border(place.get()));
    let grow = create_memo(move || if wide.get() { 1.0 } else { 0.0 });
    view! {
        <Frame fill={fill} border={border} radius=Radius::Control padding=INSET>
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
    place: Placed,
    pressed: Prop<bool>,
    busy: Memo<bool>,
    wide: Memo<bool>,
    image: Prop<Option<Image>>,
    placeholder: Prop<bool>,
    widest: Option<Prop<String>>,
    leading: Option<Child>,
) -> NodeId {
    let justify = create_memo(move || match wide.get() {
        true => Justify::Center,
        false => Justify::Start,
    });
    let padding = create_memo(move || {
        let (label, _, vertical) = place.get().split_padding();
        Padding::symmetric(label, vertical)
    });
    view! {
        <Tooltip label={handle.tooltip}>
            <HalfFace handle role pressed place side=Side::Leading padding={padding}>
                <ButtonContent
                    handle
                    role
                    text={place.look(|place| place.text(false))}
                    image
                    busy={busy}
                    justify={justify}
                    placeholder
                    widest
                    leading
                />
            </HalfFace>
        </Tooltip>
    }
}

#[component]
pub(super) fn ArrowFace(handle: ButtonHandle, role: Memo<ButtonRole>, place: Placed) -> NodeId {
    let padding = create_memo(move || {
        let (_, arrow, vertical) = place.get().split_padding();
        Padding::symmetric(arrow, vertical)
    });
    let ButtonHandle {
        disabled, tooltip, ..
    } = handle;
    let (ink, strength) = unavailable(disabled, move || role.get().label());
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
                <HalfFace handle role place side=Side::Trailing padding={padding}>
                    <Frame opacity={strength}>
                        <List
                            direction=Direction::Horizontal
                            align=Align::Center
                            spacing=Space::None
                        >
                            <Text
                                size={place.look(|place| place.text(false))}
                                color={ink}
                                align=TextAlign::Center
                            >
                                <Icon glyph=ICON_CHEVRON_DOWN />
                            </Text>
                        </List>
                    </Frame>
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
    #[prop(default = false)] pressed: Prop<bool>,
    place: Placed,
    side: Side,
    padding: Memo<Padding>,
    children: Child,
) -> NodeId {
    let ButtonHandle {
        hovered,
        held,
        focused,
        disabled,
        ..
    } = handle;
    let fill = create_memo(move || {
        let (hovered, held) = (hovered.get(), held.get() || pressed.get());
        match !disabled.get() && (hovered || held) {
            true => role.get().fill(Place::Row, false, hovered, held),
            false => ColorRole::None,
        }
    });
    // Within the frame's inset the two are as tall as another button.
    let row = place.row();
    let height = create_memo(move || match place.get().height(false, row.get()) {
        Length::AtLeast(size) => Length::AtLeast(Size::Custom(size.px() - 2.0 * INSET.px())),
        height => height,
    });
    view! {
        <Frame
            focus={focused}
            focus_offset=Stroke::Focus
            radius=Radius::Control
            corners={side.corners()}
        >
            <Frame
                fill={fill}
                radius={Radius::Control.within(INSET.px())}
                corners={side.corners()}
                padding
                height
                align={Align2::new(Align::Stretch, Align::Center)}
            >
                {children}
            </Frame>
        </Frame>
    }
}
