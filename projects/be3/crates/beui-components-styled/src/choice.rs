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

use crate::place::{Place, Placed};
use crate::segmented_control::TRACK_PADDING;
use crate::text::{Text, TextColor};
use crate::theme::use_tap_height;
use crate::tokens::Length;
use beui_view::types::{Align, Align2, Direction, MainPointer};

pub(crate) const OPTION_SPACING: Space = Space::Sm;
const MARK_SPACING: Space = Space::Md;
const MARK_BOX: Size = Size::Custom(18.0);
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
        let label = option.label();
        let button = view! {
            <ChoiceOption
                value={option.value().clone()}
                label={move || match label.is_alive() {
                    true => label.get(),
                    false => String::new(),
                }}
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
    view! {
        <Choice api values selected kind=ChoiceKind::Radio direction label>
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
            radius=Radius::Md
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

#[component]
fn RadioMark(checked: Memo<bool>) -> NodeId {
    let ring_color =
        create_memo(move || Some(Border::new(ring(checked.get())).width(Stroke::Focus)));
    view! {
        <Frame
            width=MARK_BOX
            height=MARK_BOX
            border={ring_color}
            radius=Radius::Full
            align=Align::Center
        >
            <Show
                value={checked}
                fallback={|| view! {
                    <Frame />
                }}
            >
                <Frame width=MARK_DOT height=MARK_DOT fill=ColorRole::Accent radius=Radius::Full />
            </Show>
        </Frame>
    }
}

fn ring(checked: bool) -> ColorRole {
    if checked {
        ColorRole::Accent
    } else {
        ColorRole::Border
    }
}

fn background(active: bool, hovered: bool) -> ColorRole {
    match (active, hovered) {
        (true, _) => ColorRole::AccentSoft,
        (false, true) => ColorRole::State(StateShade::Hover),
        _ => ColorRole::None,
    }
}

/// In a tool bar under a finger, what its track leaves of the height of the tools beside it.
fn use_segment_height() -> Memo<Length> {
    let place = Placed::here();
    let row = place.row();
    let tap = use_tap_height();
    let pointer = use_main_pointer();
    create_memo(move || match (place.get(), pointer.get()) {
        (Place::Bar, MainPointer::Coarse) => {
            Length::AtLeast(Size::Custom(row.get().px() - 2.0 * TRACK_PADDING.px()))
        }
        _ => tap.get(),
    })
}

#[component]
pub(super) fn SegmentFace(handle: ChoiceOptionHandle) -> NodeId {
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
            radius=Radius::Sm
            height={use_segment_height()}
            align={Align2::new(Align::Stretch, Align::Center)}
            padding=SEGMENT_PADDING
        >
            <Text overflow=Overflow::Ellipsis color={label_color} align=TextAlign::Center>
                {label}
            </Text>
        </Frame>
    }
}
