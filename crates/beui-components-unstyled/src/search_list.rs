use be_lib_stable_hash::HashMap;
use std::cell::RefCell;
use std::hash::Hash;

use accesskit::{Node, Role};
use beui_view::primitives::*;
use beui_view::reactive::KeyAt;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::KeyPhase;
use beui_view::types::{Key, KeyPress};

use crate::roving::{CompositeItem, CompositeItemHandle, Roving, RovingOptions};
use crate::scroll::{Scroll, ScrollStyle};
use crate::text_input::{TextInput, TextInputHandle, TextInputStyle};
use beui_view::types::Track;

const EXACT: u32 = 100;
const PREFIX: u32 = 90;
const WORD_PREFIX: u32 = 75;
const CONTAINS: u32 = 50;
const SCATTERED: u32 = 30;
const TITLE_WEIGHT: u32 = 4;
const TERM_WEIGHT: u32 = 2;
const DETAIL_WEIGHT: u32 = 1;

pub struct SearchRowHandle<K> {
    pub key: K,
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
    rows: Stored<RefCell<HashMap<K, NodeRef>>>,
    page: usize,
    columns: Memo<usize>,
    on_choose: Callback<K>,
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
        let row = self.rows.try_value().and_then(|rows| {
            let rows = rows.borrow();
            rows.get(key).and_then(NodeRef::try_get)
        });
        if let Some(row) = row {
            row.reveal();
        }
    }

    fn submit(&self) {
        if let Some(key) = self.highlighted.get_untracked() {
            self.choose(key);
        }
    }

    fn navigate(&self, press: KeyPress) -> bool {
        if !press.pressed || press.modifiers.ctrl || press.modifiers.alt {
            return false;
        }
        let columns = self.columns.get_untracked().max(1);
        let sideways = columns > 1 && matches!(press.key, Key::ArrowLeft | Key::ArrowRight);
        let moves = sideways
            || matches!(
                press.key,
                Key::ArrowDown | Key::ArrowUp | Key::PageDown | Key::PageUp | Key::Home | Key::End
            );
        let choosable = self.choosable();
        if !moves || choosable.is_empty() {
            return moves;
        }
        let at = self
            .highlighted
            .get_untracked()
            .and_then(|key| choosable.iter().position(|other| *other == key));
        let last = choosable.len() - 1;
        let page = self.page * columns;
        let next = match press.key {
            Key::ArrowRight => at.map_or(0, |at| (at + 1).min(last)),
            Key::ArrowLeft => at.map_or(0, |at| at.saturating_sub(1)),
            Key::ArrowDown => at.map_or(0, |at| (at + columns).min(last)),
            Key::ArrowUp => at.map_or(0, |at| at.saturating_sub(columns)),
            Key::PageDown => at.map_or(0, |at| (at + page).min(last)),
            Key::PageUp => at.map_or(0, |at| at.saturating_sub(page)),
            Key::Home => 0,
            _ => last,
        };
        let key = choosable[next].clone();
        self.highlight_quietly(Some(key.clone()));
        self.reveal(&key);
        true
    }
}

#[component]
pub fn SearchList<K>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<SearchListApi<K>>,
    query: Signal<String>,
    highlighted: Signal<Option<K>>,
    rank: Func<String, Vec<K>>,
    enabled: Option<Func<K, bool>>,
    #[prop(default = true)] highlight_first: bool,
    #[prop(default = 8)] page: usize,
    #[prop(default = 1)] columns: Prop<usize>,
    on_choose: Callback<K>,
    #[prop(default = false)] focused: Prop<bool>,
    #[prop(default = true)] keyboard_on_focus: bool,
    on_focus_change: Callback<bool>,
    placeholder: Prop<String>,
    style: TextInputStyle,
    search_accessibility: Option<Prop<Node>>,
    field: RenderFn<TextInputHandle, NodeId>,
    list_height: Prop<f32>,
    #[prop(default = false)] fill_height: Prop<bool>,
    spacing: f32,
    scroll: ScrollStyle,
    /// Each row's accessible name.
    row_label: Func<K, String>,
    /// Whether a row reads as selected; else the highlighted row does.
    row_selected: Option<Func<K, bool>>,
    /// Whether a checkbox row is checked, or `None` for one that is not a checkbox.
    row_toggled: Option<Func<K, Option<bool>>>,
    row: RenderFn<SearchRowHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let enabled = enabled.unwrap_or_else(|| Func::new(|_| true));
    let shown = create_memo(move || {
        let query = query.get();
        rank.call(query)
    });
    let columns = create_memo(move || columns.get().max(1));
    let gridded = create_memo(move || columns.get() > 1);
    // The rows are `CompositeItem`s on a `Roving` whose focus is the highlight: the keyboard
    // stays in the search field, which names the highlighted row as its active descendant.
    let roving = Roving::new(
        shown,
        create_memo(|| None),
        RovingOptions {
            disabled: Some(Func::new(move |key: K| !enabled.call(key))),
            focus: Some(highlighted),
            active_descendant: true,
            ..RovingOptions::default()
        },
    );
    let accessibility = RowAccessibility {
        label: row_label,
        selected: row_selected,
        toggled: row_toggled,
    };
    let state = State {
        search: NodeRef::new(),
        shown,
        enabled,
        highlighted,
        roving,
        active: create_signal(None),
        quiet: store(RefCell::default()),
        rows: store(RefCell::default()),
        page,
        columns,
        on_choose,
    };
    api.fill(SearchListApi(state));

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

    let highlight = create_selector(move || highlighted.get());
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
    let search_accessibility = Prop::dynamic(move || {
        let mut node = search_accessibility.get();
        if let Some(row) = active.get() {
            node.set_active_descendant(accessibility_reference(row));
        }
        node
    });
    let list = view! {
        <List spacing>
            <TextInput
                @node_ref={&state.search}
                value={query}
                focused
                keyboard_on_focus
                placeholder
                style
                accessibility={search_accessibility}
                content={Render::new(move |handle: TextInputHandle| field.call(handle))}
                on_focus_change={move |has_focus: bool| on_focus_change.call(has_focus)}
                on_submit={move |_: String| state.submit()}
            />
            <ListItem
                length={move || fill_height.get().then(|| list_height.get())}
                max=list_height
                shrink=1.0
            >
                <Scroll fit=true style={scroll}>
                    <Show
                        value={gridded}
                        fallback={move || view! {
                            <ForEach value={shown}>|key: K|
                                <SearchRow state key accessibility row highlight />
                            </ForEach>
                        }}
                    >
                        <Grid
                            columns={move || vec![Track::Fraction(1.0); columns.get()]}
                            column_spacing=spacing
                            row_spacing=spacing
                        >
                            <ForEach value={shown}>|key: K|
                                <SearchRow state key accessibility row highlight />
                            </ForEach>
                        </Grid>
                    </Show>
                </Scroll>
            </ListItem>
        </List>
    };
    create_effect(move || {
        let Some(key) = highlighted.get() else {
            return;
        };
        let quiet = state.quiet.value().borrow_mut().take();
        if quiet.as_ref() != Some(&key) {
            untrack(|| state.reveal(&key));
        }
    });
    list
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

#[component]
fn SearchRow<K>(
    state: State<K>,
    key: K,
    accessibility: RowAccessibility<K>,
    row: RenderFn<SearchRowHandle<K>, NodeId>,
    highlight: Selector<Option<K>>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let button = NodeRef::new();
    state.rows.value().borrow_mut().insert(key.clone(), button);
    on_cleanup({
        let key = key.clone();
        move || {
            if let Some(rows) = state.rows.try_value() {
                let mut rows = rows.borrow_mut();
                if rows.get(&key) == Some(&button) {
                    rows.remove(&key);
                }
            }
        }
    });
    let highlighted = highlight.memo(Some(key.clone()));
    let enabled = create_memo({
        let key = key.clone();
        move || state.enabled.call(key.clone())
    });
    let RowAccessibility {
        label,
        selected,
        toggled,
    } = accessibility;
    let (label_key, selected_key, toggled_key) = (key.clone(), key.clone(), key.clone());
    let (hover_key, click_key) = (key.clone(), key.clone());
    let built = view! {
        <CompositeItem
            @node_ref={&button}
            roving={state.roving}
            item_key={key.clone()}
            role=Role::ListBoxOption
            label={move || label.call(label_key.clone())}
            selected={move || Some(match selected {
                Some(selected) => selected.call(selected_key.clone()),
                None => highlighted.get(),
            })}
            toggled={move || toggled.and_then(|toggled| toggled.call(toggled_key.clone()))}
            on_click={move || state.choose(click_key.clone())}
        >|handle: CompositeItemHandle| {
            let (hovered, pointed) = (handle.hovered, handle.pointed);
            let hover_key = hover_key.clone();
            create_effect(move || {
                if pointed.get() && enabled.get_untracked() {
                    untrack(|| state.highlight_quietly(Some(hover_key.clone())));
                }
            });
            row.call(SearchRowHandle {
                key: key.clone(),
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
        let rows = self.0.rows.value();
        let rows = rows.borrow();
        rows.get(key).and_then(NodeRef::try_get)
    }
}

pub fn rank<T>(items: &[T], query: &str, score: impl Fn(&T, &str) -> Option<u32>) -> Vec<usize> {
    let mut scored: Vec<(u32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| Some((score(item, query)?, index)))
        .collect();
    scored.sort_by(|(a, first), (b, second)| b.cmp(a).then(first.cmp(second)));
    scored.into_iter().map(|(_, index)| index).collect()
}

pub fn substring_score(text: &str, query: &str) -> Option<u32> {
    let text = text.to_lowercase();
    query
        .split_whitespace()
        .all(|word| text.contains(&word.to_lowercase()))
        .then_some(0)
}

pub fn fuzzy_score(title: &str, terms: &[String], detail: &str, query: &str) -> Option<u32> {
    let query = query.trim().to_lowercase();
    let mut total = match word_score(title, &query, false) {
        Some(whole) if query.contains(' ') => whole * TITLE_WEIGHT,
        _ => 0,
    };
    for word in query.split_whitespace() {
        let title = word_score(title, word, true).map(|score| score * TITLE_WEIGHT);
        let terms = terms
            .iter()
            .filter_map(|term| word_score(term, word, false))
            .max()
            .map(|score| score * TERM_WEIGHT);
        let detail = word_score(detail, word, false).map(|score| score * DETAIL_WEIGHT);
        total += [title, terms, detail].into_iter().flatten().max()?;
    }
    Some(total)
}

fn word_score(field: &str, word: &str, scattered: bool) -> Option<u32> {
    let field = field.to_lowercase();
    if field == word {
        return Some(EXACT);
    }
    if field.starts_with(word) {
        return Some(PREFIX);
    }
    let starts_a_word = field.match_indices(word).any(|(at, _)| {
        field[..at]
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric())
    });
    if starts_a_word {
        return Some(WORD_PREFIX);
    }
    if field.contains(word) {
        return Some(CONTAINS);
    }
    if !scattered {
        return None;
    }
    let mut wanted = word.chars().peekable();
    let (mut first, mut last) = (None, 0);
    for (at, letter) in field.chars().enumerate() {
        if wanted.peek() == Some(&letter) {
            wanted.next();
            first.get_or_insert(at);
            last = at;
        }
    }
    if wanted.peek().is_some() {
        return None;
    }
    let span = (last + 1 - first.unwrap_or(0)) as u32;
    let length = word.chars().count() as u32;
    Some(SCATTERED * length / span.max(length))
}
