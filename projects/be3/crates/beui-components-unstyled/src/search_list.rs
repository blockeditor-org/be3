use std::cell::RefCell;
use std::hash::Hash;

use accesskit::{Node, Role};
use beui_view::reactive::KeyAt;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::KeyPhase;
use beui_view::types::{Key, KeyPress};

use crate::roving::{
    CompositeItem, CompositeItemHandle, Navigation, Roving, RovingFocus, RovingLayout,
    RovingOptions,
};
use crate::text_input::{TextInput, TextInputHandle};
use crate::{TextAreaGeometry, TextRow};

#[derive(Clone, Copy)]
pub struct SearchRowHandle {
    pub highlighted: Memo<bool>,
    pub enabled: Memo<bool>,
    pub hovered: ReadSignal<bool>,
}

struct State<K: 'static> {
    search: NodeRef,
    shown: Memo<Vec<K>>,
    enabled: Func<K, bool>,
    highlighted: Signal<Option<K>>,
    roving: Roving<K>,
    active: Signal<Option<NodeId>>,
    quiet: Stored<RefCell<Option<K>>>,
    gridded: Memo<bool>,
    reads: RowAccessibility<K>,
    highlight: Selector<Option<K>>,
    on_choose: Callback<K>,
}

/// What a [`SearchField`] needs of its list, whatever keys its rows.
#[derive(Clone, Copy)]
struct FieldRoot {
    search: NodeRef,
    query: Signal<String>,
    focused: Memo<bool>,
    keyboard_on_focus: bool,
    accessibility: Memo<Node>,
    submit: Callback<()>,
    on_focus_change: Callback<bool>,
}

impl<K: 'static> Clone for State<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: 'static> Copy for State<K> {}

impl<K: Clone + Eq + Hash + 'static> State<K> {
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
            self.on_choose.call(key);
        }
    }

    fn highlight_quietly(&self, key: Option<K>) {
        if self.highlighted.get_untracked() != key {
            *self.quiet.value().borrow_mut() = key.clone();
            self.highlighted.set(key);
        }
    }

    fn reveal(&self, key: &K) {
        if let Some(row) = self.roving.node_of(key) {
            row.reveal();
        }
    }

    fn submit(&self) {
        if let Some(key) = self.highlighted.get_untracked() {
            self.choose(key);
        }
    }

    /// The field's arrow, page, Home and End keys, which move the highlight through the
    /// rows' `Roving` (a column, or rows of a grid as laid out), from the first enabled row
    /// (the last for End) when nothing is highlighted.
    fn navigate(&self, press: KeyPress) -> bool {
        if !press.pressed || press.modifiers.ctrl || press.modifiers.alt {
            return false;
        }
        let gridded = self.gridded.get_untracked();
        let moves = (gridded && matches!(press.key, Key::ArrowLeft | Key::ArrowRight))
            || matches!(
                press.key,
                Key::ArrowDown | Key::ArrowUp | Key::PageDown | Key::PageUp | Key::Home | Key::End
            );
        if !moves {
            return false;
        }
        let navigation = Navigation::new(match gridded {
            true => RovingLayout::Wrapped,
            false => RovingLayout::Column,
        });
        let choosable = self.choosable();
        let (Some(first), Some(last)) = (choosable.first(), choosable.last()) else {
            return true;
        };
        let from = self
            .highlighted
            .get_untracked()
            .filter(|key| choosable.contains(key));
        let to = match from {
            Some(from) => self.roving.target(&from, press.key, navigation),
            None if press.key == Key::End => Some(last.clone()),
            None => Some(first.clone()),
        };
        if let Some(key) = to {
            self.highlight_quietly(Some(key.clone()));
            self.reveal(&key);
        }
        true
    }
}

/// The root of a searchable list, which lays out nothing itself: what it builds, given the keys
/// that match `query` in their order, places a [`SearchField`] and a [`SearchRow`] for each key.
///
/// The keyboard stays in the field, which names the highlighted row as its active descendant:
/// Up, Down, Page Up, Page Down, Home and End move the highlight, Left and Right too while the
/// rows are `gridded`, and Enter chooses the highlighted row.
#[component]
pub fn SearchList<K>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<SearchListApi<K>>,
    query: Signal<String>,
    highlighted: Signal<Option<K>>,
    rank: Func<String, Vec<K>>,
    enabled: Option<Func<K, bool>>,
    #[prop(default = true)] highlight_first: bool,
    /// Whether the rows are laid out in a grid rather than a column.
    #[prop(default = false)]
    gridded: Prop<bool>,
    on_choose: Callback<K>,
    #[prop(default = false)] focused: Prop<bool>,
    #[prop(default = true)] keyboard_on_focus: bool,
    on_focus_change: Callback<bool>,
    search_accessibility: Option<Prop<Node>>,
    /// Each row's accessible name.
    row_label: Func<K, String>,
    /// Whether a row reads as selected; else the highlighted row does.
    row_selected: Option<Func<K, bool>>,
    /// Whether a checkbox row is checked, or `None` for one that is not a checkbox.
    row_toggled: Option<Func<K, Option<bool>>>,
    #[prop(children)] content: Render<Memo<Vec<K>>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let enabled = enabled.unwrap_or_else(|| Func::new(|_| true));
    let shown = create_memo(move || {
        let query = query.get();
        rank.call(query)
    });
    // The rows are `CompositeItem`s on a `Roving` whose focus is the highlight.
    let roving = Roving::new(
        shown,
        create_memo(|| None),
        RovingOptions {
            disabled: Some(Func::new(move |key: K| !enabled.call(key))),
            focus: RovingFocus::ActiveDescendant(highlighted),
            ..RovingOptions::default()
        },
    );
    let state = State {
        search: NodeRef::new(),
        shown,
        enabled,
        highlighted,
        roving,
        active: create_signal(None),
        quiet: store(RefCell::default()),
        gridded: create_memo(move || gridded.get()),
        reads: RowAccessibility {
            label: row_label,
            selected: row_selected,
            toggled: row_toggled,
        },
        highlight: create_selector(move || highlighted.get()),
        on_choose,
    };
    api.fill(SearchListApi(state));
    provide_context(state);

    let searched = store(RefCell::new(query.get_untracked()));
    create_effect(move || {
        let shown = shown.get();
        let requeried = query.with(|query| *searched.value().borrow() != *query);
        let empty = query.with(|query| {
            *searched.value().borrow_mut() = query.clone();
            query.trim().is_empty()
        });
        let current = highlighted.get();
        untrack(|| {
            let choosable = |key: &K| shown.contains(key) && enabled.call(key.clone());
            if current.as_ref().is_some_and(choosable) && !(requeried && highlight_first) {
                return;
            }
            if current.is_none() && empty && !highlight_first {
                return;
            }
            let first = shown.iter().find(|key| choosable(key)).cloned();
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
    provide_context(FieldRoot {
        search: state.search,
        query,
        focused: create_memo(move || focused.get()),
        keyboard_on_focus,
        accessibility: create_memo(move || {
            let mut node = search_accessibility.get();
            if let Some(row) = active.get() {
                node.set_active_descendant(accessibility_reference(row));
            }
            node
        }),
        submit: Callback::new(move |()| state.submit()),
        on_focus_change,
    });
    let built = content.call(shown);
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
pub fn SearchField(
    #[prop(default = String::new())] placeholder: Prop<String>,
    geometry: Prop<TextAreaGeometry>,
    text: RenderFn<TextRow, NodeId>,
    #[prop(children)] content: Render<TextInputHandle, NodeId>,
) -> NodeId {
    let root = use_context::<FieldRoot>().expect("a `SearchField` is placed in a `SearchList`");
    view! {
        <TextInput
            @node_ref={&root.search}
            value={root.query}
            focused={root.focused}
            keyboard_on_focus={root.keyboard_on_focus}
            placeholder
            geometry
            text
            accessibility={root.accessibility}
            content
            on_focus_change={root.on_focus_change}
            on_submit={move |_: String| root.submit.call(())}
        />
    }
}

/// What a search list's rows read as, besides their role.
struct RowAccessibility<K: 'static> {
    label: Func<K, String>,
    selected: Option<Func<K, bool>>,
    toggled: Option<Func<K, Option<bool>>>,
}

impl<K> Clone for RowAccessibility<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for RowAccessibility<K> {}

/// The row of `key` in the [`SearchList`] it is placed in: the pointer over it highlights it and
/// a press on it chooses it.
#[component]
pub fn SearchRow<K>(key: K, #[prop(children)] content: Render<SearchRowHandle, NodeId>) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let state = use_context::<State<K>>().expect("a `SearchRow` is placed in a `SearchList`");
    let button = NodeRef::new();
    let highlighted = state.highlight.memo(Some(key.clone()));
    let enabled = create_memo({
        let key = key.clone();
        move || state.enabled.call(key.clone())
    });
    let RowAccessibility {
        label,
        selected,
        toggled,
    } = state.reads;
    let (label_key, selected_key, toggled_key) = (key.clone(), key.clone(), key.clone());
    let (hover_key, click_key) = (key.clone(), key.clone());
    let built = view! {
        <CompositeItem
            @node_ref={&button}
            roving={state.roving}
            item_key=key
            role=Role::ListBoxOption
            cursor=beui_view::types::CursorIcon::PointingHand
            label={move || label.call(label_key.clone())}
            selected={move || Some(match selected {
                Some(selected) => selected.call(selected_key.clone()),
                None => highlighted.get(),
            })}
            toggled={move || toggled.and_then(|toggled| toggled.call(toggled_key.clone()))}
            on_click={move || state.choose(click_key.clone())}
        >|handle: CompositeItemHandle| {
            let (hovered, pointed) = (handle.hovered, handle.pointed);
            create_effect(move || {
                if pointed.get() && enabled.get_untracked() {
                    untrack(|| state.highlight_quietly(Some(hover_key.clone())));
                }
            });
            content.call(SearchRowHandle {
                highlighted,
                enabled,
                hovered,
            })
        }</CompositeItem>
    };
    let active = state.active;
    let own = button.get();
    create_effect(move || match highlighted.get() {
        true => active.set(Some(own)),
        false => {
            if active.get_untracked() == Some(own) {
                active.set(None);
            }
        }
    });
    built
}

pub struct SearchListApi<K: 'static>(State<K>);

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
