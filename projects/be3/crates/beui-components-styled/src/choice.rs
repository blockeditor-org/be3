use crate::state_shade::StateShade;
use std::hash::Hash;

use crate::frame::{Border, ColorRole, Frame, Radius};
use beui_view::reactive::NodeId;
use beui_view::types::Overflow;
use beui_view::types::TextAlign;

use crate::list::List;
use crate::select::Select;
use crate::tokens::{Padding, Size, Space, Stroke};
use beui_components_unstyled::{
    Choice, ChoiceApi, ChoiceButton, ChoiceButtonHandle, ChoiceOption, FirstFit,
};
use beui_view::reactive::*;

use crate::text::{Text, TextColor};
pub(super) use beui_components_unstyled::ChoiceKind as Kind;
use beui_view::types::{Align, Direction};

pub(crate) const OPTION_SPACING: Space = Space::Sm;
const MARK_SPACING: Space = Space::Md;
const MARK_BOX: Size = Size::Custom(18.0);
const MARK_DOT: Size = Size::Custom(8.0);
const OPTION_PADDING: Padding = Padding::symmetric(Space::Lg, Space::Sm);
const SEGMENT_PADDING: Padding = Padding::symmetric(Space::Lg, Space::Xs);

/// A `Choice` of `options`, in a line of buttons that each show `face`.
#[component]
pub(super) fn ChoiceLine<T>(
    api: ComponentRef<ChoiceApi<T>>,
    options: Run<ChoiceOption<T>>,
    selected: Binding<Option<T>>,
    kind: Kind,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = Direction::Horizontal)] direction: Direction,
    spacing: Space,
    #[prop(children)] face: RenderFn<ChoiceButtonHandle, NodeId>,
) -> NodeId
where
    T: Clone + Eq + Hash + 'static,
{
    let held = options.clone();
    let values = create_memo(move || {
        let options = held.items();
        options
            .iter()
            .map(|option| option.value().clone())
            .collect::<Vec<_>>()
    });
    let buttons = options.build_keyed(move |option, _| {
        let label = option.label();
        let button = view! {
            <ChoiceButton
                value={option.value().clone()}
                label={move || match label.is_alive() {
                    true => label.get(),
                    false => String::new(),
                }}
            >|handle: ChoiceButtonHandle| {
                face.call(handle)
            }</ChoiceButton>
        };
        if let Some(test_id) = option.test_id() {
            bind_test_id(button, test_id);
        }
        view! {
            <ListItem>{button}</ListItem>
        }
    });
    view! {
        <Choice api values selected kind direction label>
            <List direction spacing children={buttons} />
        </Choice>
    }
}

#[component]
pub(super) fn OptionFace(kind: Kind, handle: ChoiceButtonHandle) -> NodeId {
    let ChoiceButtonHandle {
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
            padding=OPTION_PADDING
        >
            <ChoiceLabel kind label color={label_color} checked={selected} />
        </Frame>
    }
}

#[component]
fn ChoiceLabel(
    kind: Kind,
    label: Memo<String>,
    color: Prop<TextColor>,
    checked: Memo<bool>,
) -> NodeId {
    let align = if kind == Kind::Tabs {
        TextAlign::Center
    } else {
        TextAlign::Start
    };
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=MARK_SPACING>
            {(kind == Kind::Radio).then(|| view! {
                <RadioMark checked={checked} />
            })}
            <ListItem grow=1.0>
                <Text overflow=Overflow::Ellipsis color align>{label}</Text>
            </ListItem>
        </List>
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

pub(super) struct Wide<T: 'static> {
    pub options: Run<ChoiceOption<T>>,
    pub selected: Binding<Option<T>>,
}

/// Tabs or segments that become a `Select` without room for every option. Both
/// bind one value, which is always chosen.
#[component]
pub(super) fn Collapsing<T>(
    options: Children<ChoiceOption<T>>,
    #[prop(required)] selected: Binding<T>,
    label: Memo<String>,
    #[prop(children)] wide: Render<Wide<T>, NodeId>,
) -> NodeId
where
    T: Clone + PartialEq + 'static,
{
    let options = options.into_run();
    let shown = Prop::dynamic(move || Some(selected.get()));
    let chosen = Binding::new(shown, move |chosen: Option<T>| {
        if let Some(chosen) = chosen {
            selected.set(chosen);
        }
    });
    let narrow = options.clone();
    let wide = wide.call(Wide {
        options,
        selected: chosen,
    });
    view! {
        <FirstFit>
            {wide}
            <Select options={narrow} selected={chosen} label />
        </FirstFit>
    }
}

#[component]
pub(super) fn SegmentFace(handle: ChoiceButtonHandle) -> NodeId {
    let ChoiceButtonHandle {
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
            padding=SEGMENT_PADDING
        >
            <Text overflow=Overflow::Ellipsis color={label_color} align=TextAlign::Center>
                {label}
            </Text>
        </Frame>
    }
}
