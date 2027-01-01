use crate::state_shade::StateShade;
use std::hash::Hash;

use crate::frame::{Border, ColorRole, Frame, Radius};
use beui_view::reactive::NodeId;
use beui_view::types::Overflow;
use beui_view::types::TextAlign;

use crate::list::List;
use crate::tokens::{Padding, Size, Space, Stroke};
use beui_components_unstyled::{
    Choice, ChoiceApi, ChoiceItem, ChoiceKind, ChoiceOption, ChoiceOptionHandle,
};
use beui_view::reactive::*;

use crate::text::{Icon, Text, TextColor, Weight, use_text_room};
use crate::theme::{mark_border, use_tap_height, use_theme};
use crate::tooltip::Tooltip;
use beui_view::types::{Align, Align2, Direction};

pub(crate) const OPTION_SPACING: Space = Space::Sm;
const MARK_SPACING: Space = Space::Md;
pub(crate) const MARK_BOX: Size = Size::Custom(18.0);
const MARK_DOT: Size = Size::Custom(8.0);
const OPTION_PADDING: Padding = Padding::symmetric(Space::Lg, Space::Sm);
const SEGMENT_PADDING: Padding = Padding::symmetric(Space::Lg, Space::Xs);

/// A `Choice` of `options`, one of them picked as a radio button is, in a line of buttons that
/// each show `face`.
#[component]
pub(super) fn ChoiceLine<T>(
    api: ComponentRef<ChoiceApi<T>>,
    options: Children<ChoiceItem<T>>,
    selected: Binding<Option<T>>,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = Direction::Horizontal)] direction: Direction,
    /// Whether the options are places, each opened by a press, Enter or Space.
    #[prop(default = false)]
    opens: bool,
    spacing: Space,
    #[prop(children)] face: RenderFn<ChoiceOptionHandle, NodeId>,
) -> NodeId
where
    T: Clone + Eq + Hash + 'static,
{
    let options = options.into_run();
    let held = options.clone();
    let values = create_memo(move || {
        let options = held.items();
        options
            .iter()
            .map(|option| option.value().clone())
            .collect::<Vec<_>>()
    });
    // Without room along a row the options give up width, their labels ellipsized.
    let shrink = match direction {
        Direction::Horizontal => 1.0,
        Direction::Vertical => 0.0,
    };
    let buttons = options.build_keyed(move |option, _| {
        let (label, glyph) = (option.label(), option.glyph());
        let button = view! {
            <ChoiceOption
                value={option.value().clone()}
                label={move || match label.is_alive() {
                    true => label.get(),
                    false => String::new(),
                }}
                glyph
            >|handle: ChoiceOptionHandle| {
                face.call(handle)
            }</ChoiceOption>
        };
        if let Some(test_id) = option.test_id() {
            bind_test_id(button, test_id);
        }
        view! {
            <ListItem shrink>{button}</ListItem>
        }
    });
    let kind = match opens {
        true => ChoiceKind::Tabs,
        false => ChoiceKind::Radio,
    };
    view! {
        <Choice api values selected kind direction label follow={!opens}>
            <List direction spacing children={buttons} />
        </Choice>
    }
}

#[component]
pub(super) fn OptionFace(handle: ChoiceOptionHandle) -> NodeId {
    let ChoiceOptionHandle {
        label,
        selected,
        hovered,
        focused,
        ..
    } = handle;
    let label_color = create_memo(move || match selected.get() {
        true => TextColor::Default,
        false => TextColor::Muted,
    });
    let fill_color = create_memo(move || background(selected.get(), hovered.get()));
    view! {
        <Frame
            fill={fill_color}
            focus={focused}
            focus_offset=Stroke::Hairline
            radius=Radius::Row
            height={use_tap_height()}
            align={Align2::new(Align::Stretch, Align::Center)}
            padding=OPTION_PADDING
        >
            <List direction=Direction::Horizontal align=Align::Center spacing=MARK_SPACING>
                <RadioMark checked={selected} />
                <ListItem grow=1.0>
                    <Text overflow=Overflow::Ellipsis color={label_color}>{label}</Text>
                </ListItem>
            </List>
        </Frame>
    }
}

/// The mark of one of several: a ring, with a dot in it for the one chosen.
#[component]
pub(crate) fn RadioMark(
    checked: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
) -> NodeId {
    let checked = checked.memo();
    let chosen = create_memo(move || match disabled.get() {
        true => ColorRole::TextMuted,
        false => ColorRole::Accent,
    });
    let side = use_text_room(MARK_BOX);
    let dot = use_text_room(MARK_DOT);
    let theme = use_theme();
    let ring = create_memo(move || {
        let color = match checked.get() {
            true => chosen.get(),
            false => mark_border(&theme),
        };
        Some(Border::new(color).width(Stroke::Focus))
    });
    view! {
        <Frame width=side height=side border={ring} radius=Radius::Full align=Align::Center>
            <Show
                value={checked}
                fallback={|| view! {
                    <Frame />
                }}
            >
                <Frame width=dot height=dot fill={chosen} radius=Radius::Full />
            </Show>
        </Frame>
    }
}

fn background(active: bool, hovered: bool) -> ColorRole {
    match (active, hovered) {
        (true, _) => ColorRole::Picked,
        (false, true) => ColorRole::State(StateShade::Hover),
        _ => ColorRole::None,
    }
}

#[component]
pub(super) fn SegmentFace(handle: ChoiceOptionHandle) -> NodeId {
    let ChoiceOptionHandle {
        label,
        glyph,
        selected,
        hovered,
        focused,
        ..
    } = handle;
    let label_color = create_memo(move || match selected.get() {
        true => TextColor::Default,
        false => TextColor::Muted,
    });
    let fill_color = create_memo(move || background(selected.get(), hovered.get()));
    view! {
        <Frame
            fill={fill_color}
            focus={focused}
            focus_offset=Stroke::Hairline
            radius=Radius::Row
            align={Align2::new(Align::Stretch, Align::Center)}
            padding=SEGMENT_PADDING
        >
            {match glyph {
                Some(glyph) => view! {
                    <Tooltip label>
                        <Text color={label_color} align=TextAlign::Center>
                            <Icon glyph />
                        </Text>
                    </Tooltip>
                },
                None => view! {
                    <Text
                        weight=Weight::Medium
                        overflow=Overflow::Ellipsis
                        color={label_color}
                        align=TextAlign::Center
                    >
                        {label}
                    </Text>
                },
            }}
        </Frame>
    }
}
