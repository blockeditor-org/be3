use std::cell::RefCell;
use std::hash::Hash;

use accesskit::{Node, Role};
use beui_view::measure::{visible_rect, window_rect};
use beui_view::primitives::{Frame, List};
use beui_view::reactive::KeyAt;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::KeyPhase;
use beui_view::types::{Key, KeyPress, PointerPress, Pos2, Rect, vec2};

use crate::roving::{
    CompositeEntry, CompositeEntryHandle, Navigation, Roving, RovingFocus, RovingLayout,
    RovingOptions,
};
use crate::status::Status;
use crate::text_input::{TextInput, TextInputHandle};
use crate::{TextAreaGeometry, TextRowHandle};

#[derive(Clone, Copy)]
pub struct SearchListRowHandle {
    pub highlighted: Memo<bool>,
    pub enabled: Memo<bool>,
}

struct SearchListRoot<K: 'static> {
    search: NodeRef,
    query: Signal<String>,
    shown: Memo<Vec<K>>,
    enabled: Func<K, bool>,
    highlighted: Signal<Option<K>>,
    roving: Roving<K>,
    active: Signal<Option<NodeId>>,
    /// The list box the rows are in, where one is placed (`SearchListOptions`).
    options: NodeRef,
    /// The row a press is on.
    pressed: Stored<RefCell<Option<K>>>,
    quiet: Stored<RefCell<Option<K>>>,
    /// The row highlighted for being the first, until the person highlights one.
    first: Stored<RefCell<Option<K>>>,
    /// Whether the keys moved the highlight since something was last typed.
    moved: StoredCell<bool>,
    highlight: Selector<Option<K>>,
    on_select: Callback<K>,
    pending: Memo<bool>,
}

/// What a [`SearchListField`] needs of its list, whatever keys its rows.
#[derive(Clone, Copy)]
struct SearchListFieldRoot {
    search: NodeRef,
    options: NodeRef,
    query: Signal<String>,
    focused: Memo<bool>,
    accessibility: Memo<Node>,
    said: Memo<String>,
    nothing: Memo<bool>,
    submit: Callback<()>,
    on_focus_change: Callback<bool>,
}

impl<K: 'static> Clone for SearchListRoot<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: 'static> Copy for SearchListRoot<K> {}

impl<K: Clone + Eq + Hash + 'static> SearchListRoot<K> {
    fn choosable(&self) -> Vec<K> {
        let enabled = self.enabled;
        self.shown
            .get_untracked()
            .into_iter()
            .filter(|key| untrack(|| enabled.call(key.clone())))
            .collect()
    }

    fn choose(&self, key: K) {
        if untrack(|| self.enabled.call(key.clone())) {
            self.on_select.call(key);
        }
    }

    fn highlight_quietly(&self, key: Option<K>) {
        if self.highlighted.get_untracked() != key {
            *self.quiet.value().borrow_mut() = key.clone();
            self.highlighted.set(key);
        }
    }

    /// Highlights the row the person went to, which stays so as other rows come.
    fn highlight_theirs(&self, key: K) {
        *self.first.value().borrow_mut() = None;
        self.highlight_quietly(Some(key));
    }

    fn reveal(&self, key: &K) {
        if let Some(row) = self.roving.node_of(key) {
            row.reveal();
        }
    }

    /// Scrolls back to where the rows start, headings and all, and to the field where it scrolls with
    /// them.
    fn reveal_start(&self) {
        if let Some(options) = self.options.try_get() {
            options.keep_part_in_view(Rect::from_min_size(Pos2::ZERO, vec2(1.0, 0.0)));
        }
        if let Some(search) = self.search.try_get() {
            search.keep_in_view();
        }
    }

    /// Whether where the rows start is in view and no press is on one, so better ones may come above
    /// them.
    fn rests_at_start(&self) -> bool {
        let pressed = self.pressed.value();
        let pressed = pressed.borrow();
        if pressed
            .as_ref()
            .is_some_and(|key| self.shown.with_untracked(|shown| shown.contains(key)))
        {
            return false;
        }
        let options = self.options.try_get();
        let placed = options.and_then(|options| window_rect(options).zip(visible_rect(options)));
        placed.is_some_and(|(all, seen)| seen.is_positive() && seen.top() - all.top() < 1.0)
    }

    /// Chooses the highlighted row, unless the rows are still those of the text before.
    fn submit(&self) {
        if self.pending.get_untracked() {
            return;
        }
        if let Some(key) = self.highlighted.get_untracked() {
            self.choose(key);
        }
    }

    /// The field's arrow and page keys, which move the highlight through the rows as they are laid
    /// out (`RovingLayout::Wrapped`), from the first enabled one when nothing is highlighted. With
    /// Shift, or no row to go to, they are the field's own, and so are Left and Right where the
    /// highlighted row is not one of a grid, or once something is typed until the other keys move
    /// the highlight.
    fn navigate(&self, press: KeyPress) -> bool {
        let modifiers = press.modifiers;
        if !press.pressed || modifiers.ctrl || modifiers.alt || modifiers.shift {
            return false;
        }
        let choosable = self.choosable();
        let from = self
            .highlighted
            .get_untracked()
            .filter(|key| choosable.contains(key));
        let moves = match press.key {
            Key::ArrowDown | Key::ArrowUp | Key::PageDown | Key::PageUp => !choosable.is_empty(),
            Key::ArrowLeft | Key::ArrowRight => {
                let typed = self.query.with_untracked(|query| !query.is_empty());
                let theirs = !typed || self.moved.get();
                theirs
                    && from
                        .as_ref()
                        .is_some_and(|from| self.roving.is_gridded(from))
            }
            _ => false,
        };
        if !moves {
            return false;
        }
        let to = match from {
            Some(from) => {
                let navigation = Navigation::new(RovingLayout::Wrapped);
                self.roving.target(&from, press.key, navigation)
            }
            None => choosable.first().cloned(),
        };
        self.moved.set(true);
        if let Some(key) = to {
            self.highlight_theirs(key.clone());
            self.reveal(&key);
        }
        true
    }
}

/// The root of a searchable list, which lays out nothing itself: what it builds, given the keys
/// that match `query` in their order, places a [`SearchListField`] and, in a [`SearchListOptions`], a
/// [`SearchListRow`] for each key.
///
/// The keyboard stays in the field, which names the highlighted row as its active descendant:
/// Up, Down, Page Up and Page Down move the highlight, Left and Right too among rows laid out
/// beside each other, and Enter chooses the highlighted row. The pointer moves the same highlight as
/// it moves, and leaves it where it was. Once something is typed Left and Right move the caret,
/// until Up or Down moves the highlight again.
#[component]
pub fn SearchList<K>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<SearchListApi<K>>,
    query: Signal<String>,
    highlighted: Signal<Option<K>>,
    rank: Func<String, Vec<K>>,
    enabled: Option<Func<K, bool>>,
    #[prop(default = true)] highlight_first: bool,
    on_select: Callback<K>,
    #[prop(default = false)] focused: Prop<bool>,
    on_focus_change: Callback<bool>,
    search_accessibility: Option<Prop<Node>>,
    /// Whether what `query` finds is still on its way: until it comes, nothing found is not said
    /// and Enter chooses nothing.
    #[prop(default = false)]
    pending: Prop<bool>,
    /// What a screen reader is told of what is found, as it changes; else how many keys match.
    said: Option<Prop<String>>,
    #[prop(children)] face: Render<Memo<Vec<K>>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let enabled = enabled.unwrap_or_else(|| Func::new(|_| true));
    let shown = create_memo(move || {
        let query = query.get();
        rank.call(query)
    });
    // The rows are `CompositeEntry`s on a `Roving` whose focus is the highlight.
    let roving = Roving::new(
        shown,
        create_memo(|| None),
        RovingOptions {
            disabled: Some(Func::new(move |key: K| !enabled.call(key))),
            focus: RovingFocus::ActiveDescendant(highlighted),
            ..RovingOptions::default()
        },
    );
    let state = SearchListRoot {
        search: NodeRef::new(),
        query,
        shown,
        enabled,
        highlighted,
        roving,
        active: create_signal(None),
        options: NodeRef::new(),
        pressed: store(RefCell::default()),
        quiet: store(RefCell::default()),
        first: store(RefCell::default()),
        moved: StoredCell::new(false),
        highlight: create_selector(move || highlighted.get()),
        on_select,
        pending: pending.memo(),
    };
    api.fill(SearchListApi(state));
    provide_context(state);
    create_effect(move || {
        query.with(|_| ());
        state.moved.set(false);
    });

    // Counts the times the rows are to be shown from the first.
    let starts = create_signal(0_u64);
    let searched = store(RefCell::new(query.get_untracked()));
    create_effect(move || {
        let shown = shown.get();
        // The rows are those of the text before, so what they highlight is settled with the answer.
        if state.pending.get() {
            return;
        }
        let requeried = query.with(|query| *searched.value().borrow() != *query);
        let empty = query.with(|query| {
            *searched.value().borrow_mut() = query.clone();
            query.trim().is_empty()
        });
        let current = highlighted.get();
        untrack(|| {
            let choosable = |key: &K| shown.contains(key) && enabled.call(key.clone());
            let unmoved = current.is_some() && *state.first.value().borrow() == current;
            let afresh = highlight_first && (requeried || unmoved);
            if current.as_ref().is_some_and(choosable) && !afresh {
                return;
            }
            if current.is_none() && empty && !highlight_first {
                return;
            }
            let first = shown.iter().find(|key| choosable(key)).cloned();
            *state.first.value().borrow_mut() = first.clone();
            // Another first row is of better matches, which come above those shown.
            if requeried || (!empty && first != current && state.rests_at_start()) {
                starts.update(|starts| *starts += 1);
            }
            state.highlight_quietly(first);
        });
    });

    on_key(
        KeyAt::Node(state.search),
        KeyPhase::Capture,
        KeyReveal::Nothing,
        move |event| event.press().is_some_and(|press| state.navigate(press)),
    );
    let search_accessibility = crate::labelled_node(
        Role::TextInput,
        search_accessibility,
        Prop::Static(String::new()),
    );
    let active = state.active;
    create_effect(move || {
        if highlighted.with(Option::is_none) && active.get_untracked().is_some() {
            active.set(None);
        }
    });
    let answered =
        create_memo(move || !state.pending.get() && query.with(|query| !query.trim().is_empty()));
    let counted = move || match shown.with(Vec::len) {
        _ if !answered.get() => String::new(),
        0 => "Nothing matches".to_owned(),
        1 => "1 result".to_owned(),
        count => format!("{count} results"),
    };
    let said = said.unwrap_or_else(|| Prop::dynamic(counted));
    provide_context(SearchListFieldRoot {
        search: state.search,
        options: state.options,
        query,
        focused: focused.memo(),
        accessibility: create_memo(move || {
            let mut node = search_accessibility.get();
            if let Some(row) = active.get() {
                node.set_active_descendant(accessibility_reference(row));
            }
            node
        }),
        said: create_memo(move || said.get()),
        nothing: create_memo(move || answered.get() && shown.with(Vec::is_empty)),
        submit: Callback::new(move |()| state.submit()),
        on_focus_change,
    });
    let built = face.call(shown);
    // Once the rows are built: a first one that is none of them is shown elsewhere, by who builds it.
    create_effect(move || {
        if starts.get() == 0 {
            return;
        }
        untrack(|| {
            let first = state.first.value().borrow().clone();
            if first.is_some_and(|first| state.roving.node_of(&first).is_some()) {
                state.reveal_start();
            }
        });
    });
    create_effect(move || {
        let Some(key) = highlighted.get() else {
            return;
        };
        let quiet = state.quiet.value().borrow_mut().take();
        if quiet.as_ref() != Some(&key) {
            untrack(|| state.reveal(&key));
        }
    });
    built
}

/// The field of the [`SearchList`] it is placed in, whose face places the handle's `field` and
/// whose `text` draws the text, as a [`TextInput`]'s do.
#[component]
pub fn SearchListField(
    #[prop(default = String::new())] placeholder: Prop<String>,
    geometry: Prop<TextAreaGeometry>,
    text: RenderFn<TextRowHandle, NodeId>,
    #[prop(children)] face: Render<TextInputHandle, NodeId>,
) -> NodeId {
    let root = use_context::<SearchListFieldRoot>()
        .expect("a `SearchListField` is placed in a `SearchList`");
    view! {
        <List spacing=0.0>
            <Status said={root.said} />
            <TextInput
                @node_ref={&root.search}
                value={root.query}
                focused={root.focused}
                keyboard_on_focus=false
                placeholder
                geometry
                text
                accessibility={root.accessibility}
                face
                on_focus_change={root.on_focus_change}
                on_submit={move |_: String| root.submit.call(())}
            />
        </List>
    }
}

/// What the [`SearchList`] it is placed in shows while nothing matches what is typed, which its face
/// is given.
#[component]
pub fn SearchListNothing(
    #[prop(children)] face: RenderFn<Memo<String>, NodeId>,
) -> DynamicSegment<ListItem> {
    let root = use_context::<SearchListFieldRoot>()
        .expect("a `SearchListNothing` is placed in a `SearchList`");
    let typed = create_memo(move || root.query.with(|query| query.trim().to_owned()));
    view! {
        <Show value={root.nothing}>|| { face.call(typed) }</Show>
    }
}

/// The list box of a [`SearchList`], which holds its rows for a screen reader.
#[component]
pub fn SearchListOptions(children: Child) -> NodeId {
    let root = use_context::<SearchListFieldRoot>()
        .expect("a `SearchListOptions` is placed in a `SearchList`");
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::ListBox);
        root.accessibility.with(|field| {
            if let Some(label) = field.label() {
                node.set_label(label);
            }
        });
        node
    }));
    view! {
        <Frame @node_ref={&root.options}>{children}</Frame>
    }
}

/// The row of `key` in the [`SearchList`] it is placed in: the pointer over it highlights it and
/// a press on it chooses it.
#[component]
pub fn SearchListRow<K>(
    key: K,
    /// Its accessible name.
    label: Prop<String>,
    /// Whether it reads as selected; else it does while it is highlighted.
    selected: Option<Prop<bool>>,
    /// Whether a checkbox row is checked, or `None` for one that is not a checkbox.
    #[prop(default = None)]
    toggled: Prop<Option<bool>>,
    #[prop(children)] face: Render<SearchListRowHandle, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let state =
        use_context::<SearchListRoot<K>>().expect("a `SearchListRow` is placed in a `SearchList`");
    let button = NodeRef::new();
    let highlighted = state.highlight.memo({
        let key = key.clone();
        move || Some(key.clone())
    });
    let enabled = create_memo({
        let key = key.clone();
        move || state.enabled.call(key.clone())
    });
    let selected = selected.unwrap_or_else(|| highlighted.into_prop());
    let (hover_key, click_key) = (key.clone(), key.clone());
    let entry = ComponentRef::new();
    let pressed = Some(key.clone());
    let built = view! {
        <CompositeEntry
            @node_ref={&button}
            api=entry
            roving={state.roving}
            item_key=key
            role=Role::ListBoxOption
            cursor=beui_view::types::CursorIcon::PointingHand
            label
            selected={move || Some(selected.get())}
            toggled
            on_click={move || state.choose(click_key.clone())}
            on_point={move |_: PointerPress| {
                if enabled.get_untracked() {
                    state.highlight_theirs(hover_key.clone());
                }
            }}
        >|_: CompositeEntryHandle| {
            face.call(SearchListRowHandle { highlighted, enabled })
        }</CompositeEntry>
    };
    let active = state.active;
    let own = button.get();
    let pressing = entry.get().active();
    create_effect(move || {
        let held = state.pressed.value();
        let mut held = held.borrow_mut();
        match pressing.get() {
            true => held.clone_from(&pressed),
            false if *held == pressed => *held = None,
            false => {}
        }
    });
    create_effect(move || match highlighted.get() {
        true => active.set(Some(own)),
        false => {
            if active.get_untracked() == Some(own) {
                active.set(None);
            }
        }
    });
    // Its key may be highlighted on, with another row shown for it or none.
    on_cleanup(move || {
        if active.get_untracked() == Some(own) {
            active.set(None);
        }
    });
    built
}

pub struct SearchListApi<K: 'static>(SearchListRoot<K>);

impl<K: 'static> Clone for SearchListApi<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: 'static> Copy for SearchListApi<K> {}

impl<K: Clone + Eq + Hash + 'static> SearchListApi<K> {
    pub fn search(&self) -> NodeId {
        self.0.search.get()
    }

    pub fn shown(&self) -> Vec<K> {
        self.0.shown.get_untracked()
    }

    pub fn highlighted(&self) -> Option<K> {
        self.0.highlighted.get_untracked()
    }

    pub fn row(&self, key: &K) -> Option<NodeId> {
        self.0.roving.node_of(key)
    }
}
