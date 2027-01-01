use std::hash::Hash;

use accesskit::Role;

use crate::roving::{
    CompositeEntry, CompositeEntryHandle, Navigation, Roving, RovingLayout, RovingOptions,
};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;
use beui_view::types::icons::Glyph;
use beui_view::types::{CursorIcon, KeyPress};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChoiceKind {
    Tabs,
    Radio,
}

#[derive(Clone, Copy)]
pub struct ChoiceOptionHandle {
    pub label: Memo<String>,
    pub glyph: Option<Glyph>,
    pub selected: Memo<bool>,
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
}

/// One option of a `Select`, or of styled tabs, segments and radio buttons: the `value` it stands for, which the
/// control's binding holds when it is chosen, and the label it shows.
pub struct ChoiceItem<T> {
    key: u64,
    value: T,
    label: Memo<String>,
    glyph: Option<Glyph>,
    posted: Memo<String>,
    test_id: Option<Prop<String>>,
}

impl<T> TakesTestId for ChoiceItem<T> {
    type Named = Self;

    fn take_test_id(mut self, test_id: Prop<String>) -> Self {
        self.test_id = Some(test_id);
        self
    }
}

impl<T> ChoiceItem<T> {
    pub fn value(&self) -> &T {
        &self.value
    }

    pub fn label(&self) -> Memo<String> {
        self.label
    }

    pub fn glyph(&self) -> Option<Glyph> {
        self.glyph
    }

    /// What a `Form` posts for the option: its `posted`, or its label without one, as
    /// `<option>`'s `value` does.
    pub fn posted(&self) -> Memo<String> {
        self.posted
    }

    /// The id `@test_id` gave the option, which its control binds on the row it builds.
    pub fn test_id(&self) -> Option<Prop<String>> {
        self.test_id.clone()
    }
}

beui_view::value_child_type!(<T> ChoiceItem<T>);

#[component]
pub fn ChoiceItem<T>(
    value: T,
    label: Prop<String>,
    /// What a segment shows in place of its label, which is then its tooltip.
    glyph: Option<Glyph>,
    #[prop(default = String::new())] posted: Prop<String>,
) -> ChoiceItem<T>
where
    T: 'static,
{
    let label = label.memo();
    ChoiceItem {
        key: next_key(),
        value,
        label,
        glyph,
        posted: create_memo(move || {
            Some(posted.get())
                .filter(|posted| !posted.is_empty())
                .unwrap_or_else(|| label.get())
        }),
        test_id: None,
    }
}

thread_local! {
    static NEXT_KEY: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn next_key() -> u64 {
    NEXT_KEY.with(|next| {
        let key = next.get();
        next.set(key + 1);
        key
    })
}

/// Names one option for as long as it lives, wherever it moves among its siblings, so
/// rows, focus and highlights follow it rather than a position.
pub(crate) fn option_key<T>(option: &ChoiceItem<T>) -> u64 {
    option.key
}

struct ChoiceRoot<T: 'static> {
    values: Memo<Vec<T>>,
    roving: Roving<T>,
    selected: Binding<Option<T>>,
    selector: Selector<Option<T>>,
    kind: ChoiceKind,
    navigation: Navigation,
    cursor: CursorIcon,
}

impl<T> Clone for ChoiceRoot<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for ChoiceRoot<T> {}

/// The root of tabs or a radio group, by `kind`, which lays out nothing itself: what it builds
/// places a [`ChoiceOption`] for each of its `values`, in their order.
///
/// The buttons are one Tab stop, at the selected value or the first. Moving selects, unless
/// `follow` is off: then only a press, Enter or Space does. Radio
/// arrows go either way and wrap. Tabs wrap along their `direction` and ignore
/// the other arrows. Home/End select the first and last value.
///
/// `selected` holding none of the `values` shows nothing selected, so a list that changes
/// between a frame and a click never selects whatever moved into a position.
#[component]
pub fn Choice<T>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<ChoiceApi<T>>,
    values: Prop<Vec<T>>,
    selected: Binding<Option<T>>,
    kind: ChoiceKind,
    /// Which way tabs lie.
    #[prop(default = Direction::Horizontal)]
    direction: Direction,
    /// Whether the focused button taken away hands the keyboard to the one now in its place
    /// (`RovingOptions::hand_off`). Off for a dock's tab bar, whose tab carried to another bar
    /// takes the keyboard with it.
    #[prop(default = true)]
    hand_off: bool,
    /// Whether moving with the keyboard selects. Off for tabs whose selection opens another place.
    #[prop(default = true)]
    follow: bool,
    #[prop(default = CursorIcon::PointingHand)] cursor: CursorIcon,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId
where
    T: Clone + Eq + Hash + 'static,
{
    let values = values.memo();
    let roving = Roving::new(
        values,
        create_memo(move || selected.get()),
        RovingOptions {
            follow: Callback::new(move |value: T| {
                if follow && selected.with_untracked(|selected| selected.as_ref() != Some(&value)) {
                    selected.set(Some(value));
                }
            }),
            hand_off,
            ..RovingOptions::default()
        },
    );
    component_accessibility(crate::labelled_node(
        match kind {
            ChoiceKind::Tabs => Role::TabList,
            ChoiceKind::Radio => Role::RadioGroup,
        },
        None,
        label,
    ));
    let state = ChoiceRoot {
        values,
        roving,
        selected,
        selector: create_selector(move || selected.get()),
        kind,
        navigation: Navigation::wrapping(match (kind, direction) {
            (ChoiceKind::Tabs, Direction::Horizontal) => RovingLayout::Row,
            (ChoiceKind::Tabs, Direction::Vertical) => RovingLayout::Column,
            (ChoiceKind::Radio, _) => RovingLayout::Line,
        }),
        cursor,
    };
    api.fill(ChoiceApi(state));
    provide_context(state);
    content.call()
}

/// The button of `value` in the [`Choice`] it is placed in: a press or an arrow key onto it
/// selects it. `on_double_click` hears the second press of a double click.
#[component]
pub fn ChoiceOption<T>(
    value: T,
    label: Prop<String>,
    glyph: Option<Glyph>,
    on_double_click: Callback<()>,
    #[prop(children)] face: Render<ChoiceOptionHandle, NodeId>,
) -> NodeId
where
    T: Clone + Eq + Hash + 'static,
{
    let state = use_context::<ChoiceRoot<T>>().expect("a `ChoiceOption` is placed in a `Choice`");
    let ChoiceRoot {
        roving,
        kind,
        navigation,
        cursor,
        ..
    } = state;
    let label = label.memo();
    let selected = state.selector.memo({
        let value = value.clone();
        move || Some(value.clone())
    });
    let pressed = value.clone();
    let from = value.clone();
    view! {
        <CompositeEntry
            roving
            item_key=value
            role={match kind {
                ChoiceKind::Tabs => Role::Tab,
                ChoiceKind::Radio => Role::RadioButton,
            }}
            label
            selected={move || (kind == ChoiceKind::Tabs).then(|| selected.get())}
            toggled={move || (kind == ChoiceKind::Radio).then(|| selected.get())}
            cursor
            on_click={move || {
                if selected.get_untracked() {
                    return;
                }
                state.selected.set(Some(pressed.clone()));
                if untrack(|| roving.focused()).is_some() {
                    roving.focus(Some(pressed.clone()));
                }
            }}
            on_double_click
            on_key={move |press: KeyPress| roving.navigate(&from, &press, navigation)}
        >|item: CompositeEntryHandle| {
            face.call(ChoiceOptionHandle {
                label,
                glyph,
                selected,
                hovered: item.hovered,
                active: item.active,
                focused: item.focused,
            })
        }</CompositeEntry>
    }
}

pub struct ChoiceApi<T: 'static>(ChoiceRoot<T>);

impl<T> Clone for ChoiceApi<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for ChoiceApi<T> {}

impl<T: Clone + PartialEq + 'static> ChoiceApi<T> {
    /// The selected value, or `None` while it is none of the `values`.
    pub fn selected(&self) -> Option<T> {
        let selected = self.0.selected.get_untracked()?;
        let held = |values: &Vec<T>| values.contains(&selected);
        self.0.values.with_untracked(held).then_some(selected)
    }
}
