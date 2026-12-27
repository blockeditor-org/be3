use crate::actions::{Action, active_actions_from};
use be_lib_stable_hash::HashMap;
use std::rc::Rc;

use accesskit::{Node, Role};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::Glyph;
use beui_view::types::{Badge, Color, Image};

use crate::search_list::{SearchList, SearchListApi, SearchListRow, SearchListRowHandle};
use crate::window::{Window, WindowAnchor};
use be_lib_rank::{fuzzy_score, rank};
use beui_view::types::{Dismiss, Vec2};
use beui_view::window::WindowHandle;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandPaletteItem {
    pub key: String,
    pub title: String,
    pub detail: String,
    /// Marks the item at the end of its row.
    pub badge: Option<Badge>,
    pub terms: Vec<String>,
    /// The heading it is listed under with those beside it of the same group, while nothing is
    /// typed: what is typed orders the items by how well they answer it. Empty is under none.
    pub group: String,
    pub glyph: Option<Glyph>,
    pub glyph_color: Option<Color>,
    pub image: Option<Image>,
    pub shortcut: String,
    pub checked: Option<bool>,
    pub disabled: bool,
    /// The item's place as its source ranked it (higher first), which the palette keeps
    /// instead of scoring the item against what was typed: a source that searches itself, such
    /// as a full-text index, filters and orders its own results.
    pub ranked: Option<u32>,
}

impl CommandPaletteItem {
    /// How well it answers `query`, higher first: as its source ranked it, or by its text.
    pub fn score(&self, query: &str) -> Option<u32> {
        self.ranked
            .or_else(|| fuzzy_score(&self.title, &self.terms, &self.detail, query))
    }

    fn from_action(action: &Action) -> Self {
        Self {
            key: action.id().to_owned(),
            title: action.label().get(),
            glyph: action.glyph().get(),
            shortcut: action.shortcut_label().unwrap_or_default(),
            checked: action.checked().map(|checked| checked.get()),
            disabled: !action.enabled().get(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Default)]
pub enum CommandPaletteItems {
    #[default]
    Actions,
    List(Prop<Vec<CommandPaletteItem>>),
}

impl CommandPaletteItems {
    pub fn list<M1>(items: impl IntoPropValue<Prop<Vec<CommandPaletteItem>>, M1>) -> Self {
        Self::List(items.into_prop_value())
    }
}

/// What a [`CommandPaletteList`] shows, in its order: the name of a group over the first of its items,
/// and items by their key.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CommandPaletteEntry {
    Heading(String),
    Item(String),
}

/// The items of a [`CommandPaletteList`], found by its rows through context.
#[derive(Clone, Copy)]
struct CommandPaletteRoot {
    items: Memo<Vec<CommandPaletteItem>>,
    by_key: Memo<Rc<HashMap<String, usize>>>,
}

impl CommandPaletteRoot {
    fn item(&self, key: &str) -> Option<CommandPaletteItem> {
        let at = self.by_key.with(|keys| keys.get(key).copied())?;
        self.items.with(|items| items.get(at).cloned())
    }

    /// The items of `keys`, under the headings of their groups.
    fn grouped(&self, keys: &[String]) -> Vec<CommandPaletteEntry> {
        let mut entries = Vec::with_capacity(keys.len());
        let mut last = String::new();
        self.items.with(|items| {
            self.by_key.with(|at| {
                for key in keys {
                    let group = at
                        .get(key)
                        .and_then(|at| items.get(*at))
                        .map(|item| &item.group);
                    if let Some(group) = group.filter(|group| **group != last) {
                        last.clone_from(group);
                        if !group.is_empty() {
                            entries.push(CommandPaletteEntry::Heading(group.clone()));
                        }
                    }
                    entries.push(CommandPaletteEntry::Item(key.clone()));
                }
            });
        });
        entries
    }
}

/// A [`SearchList`] of [`CommandPaletteItem`]s, ranked by how well each answers what is typed: what it
/// builds places a `SearchListField`, and a heading or a [`CommandPaletteRow`] for each entry it is
/// given.
#[component]
pub fn CommandPaletteList(
    #[prop(default = ComponentRef::new())] api: ComponentRef<SearchListApi<String>>,
    items: Prop<Vec<CommandPaletteItem>>,
    query: Signal<String>,
    highlighted: Signal<Option<String>>,
    #[prop(default = false)] gridded: Prop<bool>,
    #[prop(default = false)] focused: Prop<bool>,
    /// Whether what `query` finds is still on its way: until it comes, nothing found is not said
    /// and Enter chooses nothing.
    #[prop(default = false)]
    pending: Prop<bool>,
    /// What the field reads as.
    search_accessibility: Prop<Node>,
    on_select: Callback<String>,
    #[prop(children)] face: Render<Memo<Vec<CommandPaletteEntry>>, NodeId>,
) -> NodeId {
    let items = create_memo(move || items.get());
    let by_key = create_memo(move || {
        items.with(|items| {
            Rc::new(
                items
                    .iter()
                    .enumerate()
                    .map(|(at, item)| (item.key.clone(), at))
                    .collect::<HashMap<_, _>>(),
            )
        })
    });
    let listed = CommandPaletteRoot { items, by_key };
    provide_context(listed);
    let ranked = move |query: String| {
        items.with(|items| {
            rank(items, &query, CommandPaletteItem::score)
                .into_iter()
                .map(|at| items[at].key.clone())
                .collect::<Vec<_>>()
        })
    };
    view! {
        <SearchList
            api
            query
            highlighted
            rank={ranked}
            enabled={move |key: String| listed.item(&key).is_some_and(|item| !item.disabled)}
            gridded
            focused
            pending
            search_accessibility
            on_select
        >|shown: Memo<Vec<String>>| {
            let typed = create_memo(move || query.with(|query| !query.trim().is_empty()));
            face.call(create_memo(move || {
                shown.with(|keys| match typed.get() {
                    true => keys.iter().cloned().map(CommandPaletteEntry::Item).collect(),
                    false => listed.grouped(keys),
                })
            }))
        }</SearchList>
    }
}

#[derive(Clone, Copy)]
pub struct CommandPaletteRowHandle {
    pub label: Memo<String>,
    pub detail: Memo<String>,
    pub badge: Memo<Option<Badge>>,
    pub glyph: Memo<Option<Glyph>>,
    pub glyph_color: Memo<Option<Color>>,
    pub image: Memo<Option<Image>>,
    pub shortcut: Memo<String>,
    pub checked: Memo<Option<bool>>,
    pub disabled: Memo<bool>,
    pub highlighted: Memo<bool>,
    pub hovered: ReadSignal<bool>,
}

/// The row of the item `key` names in the [`CommandPaletteList`] it is placed in.
#[component]
pub fn CommandPaletteRow(
    key: String,
    #[prop(children)] face: Render<CommandPaletteRowHandle, NodeId>,
) -> NodeId {
    let listed = use_context::<CommandPaletteRoot>()
        .expect("a `CommandPaletteRow` is placed in a `CommandPaletteList`");
    let item = create_memo({
        let key = key.clone();
        move || listed.item(&key)
    });
    let text = move |read: fn(&CommandPaletteItem) -> String| {
        create_memo(move || item.with(|item| item.as_ref().map(read).unwrap_or_default()))
    };
    let label = text(|item| item.title.clone());
    let checked = create_memo(move || item.with(|item| item.as_ref()?.checked));
    view! {
        <SearchListRow key label toggled={checked}>|row: SearchListRowHandle| {
            face.call(CommandPaletteRowHandle {
                label,
                detail: text(|item| item.detail.clone()),
                badge: create_memo(move || item.with(|item| item.as_ref()?.badge.clone())),
                glyph: create_memo(move || item.with(|item| item.as_ref()?.glyph)),
                glyph_color: create_memo(move || item.with(|item| item.as_ref()?.glyph_color)),
                image: create_memo(move || item.with(|item| item.as_ref()?.image.clone())),
                shortcut: text(|item| item.shortcut.clone()),
                checked,
                disabled: create_memo(move || !row.enabled.get()),
                highlighted: row.highlighted,
                hovered: row.hovered,
            })
        }</SearchListRow>
    }
}

#[derive(Clone, Copy)]
struct State {
    list: ComponentRef<SearchListApi<String>>,
    actions: Signal<Rc<Vec<Action>>>,
    query: Signal<String>,
    highlighted: Signal<Option<String>>,
    searching: Signal<bool>,
    open: Binding<bool>,
    lists_actions: bool,
    on_select: Callback<String>,
}

/// A [`CommandPaletteList`] in a window over everything else, which it focuses the field of as it
/// opens: its face is the window's and the list's.
#[component]
pub fn CommandPalette(
    #[prop(default = ComponentRef::new())] api: ComponentRef<CommandPaletteApi>,
    open: Binding<bool>,
    #[prop(default = CommandPaletteItems::Actions)] items: CommandPaletteItems,
    #[prop(default = create_signal(String::new()))] query: Signal<String>,
    /// Whether what `query` finds is still on its way: until it comes, nothing found is not said
    /// and Enter chooses nothing.
    #[prop(default = false)]
    pending: Prop<bool>,
    on_select: Callback<String>,
    #[prop(default = "Command palette".to_owned())] label: Prop<String>,
    #[prop(default = None)] shown_in: Prop<Option<beui_view::types::WindowId>>,
    #[prop(children)] face: RenderFn<Memo<Vec<CommandPaletteEntry>>, NodeId>,
) -> NodeId {
    let lists_actions = matches!(items, CommandPaletteItems::Actions);
    let actions = create_signal(Rc::new(Vec::<Action>::new()));
    let listed = create_memo(move || match &items {
        CommandPaletteItems::List(items) => items.get(),
        CommandPaletteItems::Actions => actions.with(|actions| {
            actions
                .iter()
                .map(CommandPaletteItem::from_action)
                .collect()
        }),
    });
    let state = State {
        list: ComponentRef::new(),
        actions,
        query,
        highlighted: create_signal(None),
        searching: create_signal(false),
        open,
        lists_actions,
        on_select,
    };
    api.fill(CommandPaletteApi(state));

    // Closed from outside (its `open` set false), it lets go of its search field too, so
    // opening it again focuses the field afresh.
    create_effect(move || match open.get() {
        true => untrack(|| start(state)),
        false => untrack(|| state.searching.set(false)),
    });

    let accessibility = create_memo(move || {
        let mut node = Node::new(Role::Dialog);
        node.set_label(label.get());
        node
    });
    let shown = create_memo(move || open.get());
    view! {
        <Window
            size=Vec2::ZERO
            own_window=false
            anchor={Some(WindowAnchor::Top)}
            blocks=true
            shown_in
            open={shown}
            on_dismiss={move |_: Dismiss| dismiss(state)}
        >|_: WindowHandle|
            <CommandPaletteList
                api={state.list}
                items={listed}
                query
                highlighted={state.highlighted}
                focused={state.searching}
                pending
                search_accessibility={accessibility}
                on_select={move |key: String| choose(state, key)}
            >|shown: Memo<Vec<CommandPaletteEntry>>| {
                face.call(shown)
            }</CommandPaletteList>
        </Window>
    }
}

fn start(state: State) {
    if state.lists_actions {
        let mut actions = active_actions_from(&focus_ancestry());
        actions.sort_by_key(|action| !action.is_enabled());
        state.actions.set(Rc::new(actions));
    }
    state.query.set(String::new());
    state.highlighted.set(None);
    state.searching.set(true);
}

fn close(state: State) {
    state.searching.set(false);
    state.open.set(false);
}

fn dismiss(state: State) {
    if state.searching.get_untracked() {
        close(state);
    }
}

fn choose(state: State, key: String) {
    let action = state.lists_actions.then(|| {
        state
            .actions
            .with_untracked(|actions| actions.iter().find(|action| action.id() == key).cloned())
    });
    close(state);
    if let Some(action) = action.flatten() {
        action.run();
    }
    state.on_select.call(key);
}

#[derive(Clone, Copy)]
pub struct CommandPaletteApi(State);

impl CommandPaletteApi {
    pub fn search(&self) -> NodeId {
        self.0.list.get().search()
    }

    pub fn shown(&self) -> Vec<String> {
        self.0
            .list
            .try_get()
            .map(|list| list.shown())
            .unwrap_or_default()
    }

    pub fn highlighted(&self) -> Option<String> {
        self.0.highlighted.get_untracked()
    }

    pub fn row(&self, key: &str) -> Option<NodeId> {
        self.0.list.try_get()?.row(&key.to_owned())
    }
}
