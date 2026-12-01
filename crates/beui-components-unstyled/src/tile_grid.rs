//! A keyed collection of tiles that wrap into rows, as icons in a file manager do: the tree's
//! sibling, with the same props for the same things (`keys`, `item`, `selected`, `menu`,
//! `pastes` and `on_paste`, `on_select`, `on_open`, `on_edit`).

use std::hash::Hash;

use accesskit::{Node, Role};

use crate::roving::{
    CompositeItem, CompositeItemHandle, ItemMenus, Navigation, Roving, RovingLayout, RovingOptions,
    WithMenu, menu_of,
};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{ClipItem, Direction, Key, KeyPress};

/// What a tile says of itself: its accessible name, which typing jumps by, and a description.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TileItem {
    pub label: String,
    pub description: String,
}

/// What a tile's face is drawn from.
pub struct TileHandle<K> {
    pub key: K,
    pub item: Memo<TileItem>,
    pub selected: Memo<bool>,
    pub focused: ReadSignal<bool>,
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
}

struct State<K: 'static> {
    keyed: Roving<K>,
    item: Func<K, TileItem>,
    on_select: Callback<K>,
    on_open: Callback<K>,
    on_edit: Callback<K>,
    menu: Option<ItemMenus<K>>,
    grid: NodeRef,
}

impl<K> Clone for State<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for State<K> {}

pub struct TileGridApi<K: 'static>(State<K>);

impl<K> Clone for TileGridApi<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for TileGridApi<K> {}

impl<K: Clone + Eq + Hash + 'static> TileGridApi<K> {
    pub fn tile_node(&self, key: &K) -> Option<NodeId> {
        self.0.keyed.node_of(key)
    }

    pub fn focused(&self) -> Option<K> {
        self.0.keyed.focused()
    }

    /// Moves the keyboard focus to the tile of `key`, so a menu can aim a paste at it.
    pub fn focus(&self, key: K) {
        self.0.keyed.focus(Some(key));
    }

    pub fn node(&self) -> NodeId {
        self.0.grid.get()
    }
}

/// Tiles in rows that wrap, each `tile` builds the face of, each a `CompositeItem` on the
/// grid's `Roving`. One Tab stop, at the focused tile (else the selected, else the first): the
/// arrows move to the next tile along a row and to the nearest one in the row above or below,
/// Home and End to the first and last; PageUp and PageDown a scroll's height of rows; typing jumps to the next tile whose label
/// starts with it, as in a tree. When the focused tile is taken away, the focus goes to the one
/// now in its place. A press or Space
/// selects (`on_select`), Enter or a double press opens (`on_open`, or selects without it),
/// F2 reports `on_edit`, and `menu` gives a tile its context menu. The grid takes the
/// clipboard formats `pastes` names for the focused tile and reports a paste as `on_paste`
/// with its key: one paste listener on the grid, which a paste reaches along the focus path.
#[component]
pub fn TileGrid<K>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<TileGridApi<K>>,
    keys: Prop<Vec<K>>,
    item: Func<K, TileItem>,
    selected: Prop<Option<K>>,
    #[prop(default = 0.0)] spacing: f32,
    tile_test_id: Option<Func<K, String>>,
    menu: Option<ItemMenus<K>>,
    pastes: Option<Func<K, Vec<String>>>,
    on_paste: Callback<(K, ClipItem)>,
    on_select: Callback<K>,
    on_open: Callback<K>,
    on_edit: Callback<K>,
    #[prop(children)] tile: Option<RenderFn<TileHandle<K>, NodeId>>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let tile = tile.expect("a tile grid requires a `tile` builder");
    let tile_test_id = tile_test_id.unwrap_or_else(|| Func::new(|_| String::new()));
    let keys = create_memo(move || keys.get());
    let selected = create_memo(move || selected.get());
    let selection = create_selector(move || selected.get());
    let keyed = Roving::new(keys, selected, RovingOptions::default());
    let grid = NodeRef::new();
    let state = State {
        keyed,
        item,
        on_select,
        on_open,
        on_edit,
        menu,
        grid,
    };
    api.fill(TileGridApi(state));
    component_accessibility(Node::new(Role::ListBox));
    keyed.listen_pastes(grid, pastes, on_paste);
    view! {
        <List @node_ref=&grid direction=Direction::Horizontal wrap=true spacing>
            <ForEach value={keys}>|key: K| {
                let item = create_memo({ let key = key.clone(); move || item.call(key.clone()) });
                view! {
                    <Tile
                        tile_key={key.clone()}
                        item
                        selected={selection.memo(Some(key.clone()))}
                        named={tile_test_id.call(key.clone())}
                        state
                        tile
                    />
                }
            }</ForEach>
        </List>
    }
}

#[component]
fn Tile<K>(
    tile_key: K,
    item: Memo<TileItem>,
    selected: Memo<bool>,
    named: String,
    state: State<K>,
    tile: RenderFn<TileHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let tile_menu = menu_of(state.menu, &tile_key);
    let (press_key, typed_key, select_key, open_key, face_key) = (
        tile_key.clone(),
        tile_key.clone(),
        tile_key.clone(),
        tile_key.clone(),
        tile_key.clone(),
    );
    view! {
        <CompositeItem
            @test_id={named}
            roving={state.keyed}
            item_key={tile_key}
            role=Role::ListBoxOption
            label={move || item.get().label}
            description={move || item.get().description}
            selected={move || Some(selected.get())}
            on_click={move || choose(state, &select_key)}
            on_activate={move || open(state, &open_key)}
            on_key={move |press: KeyPress| key_press(state, &press_key, press)}
            on_text={move |text: String| typeahead(state, &typed_key, &text)}
        >|handle: CompositeItemHandle| {
            let face = tile.call(TileHandle {
                key: face_key.clone(),
                item,
                selected,
                focused: handle.focused,
                hovered: handle.hovered,
                active: handle.active,
            });
            view! {
                <WithMenu face=face menu={tile_menu.clone()} />
            }
        }</CompositeItem>
    }
}

fn choose<K: Clone + Eq + Hash + 'static>(state: State<K>, key: &K) {
    state.keyed.focus(Some(key.clone()));
    state.on_select.call(key.clone());
}

fn open<K: Clone + Eq + Hash + 'static>(state: State<K>, key: &K) {
    state.keyed.focus(Some(key.clone()));
    match state.on_open.is_empty() {
        true => state.on_select.call(key.clone()),
        false => state.on_open.call(key.clone()),
    }
}

fn key_press<K: Clone + Eq + Hash + 'static>(state: State<K>, key: &K, press: KeyPress) -> bool {
    if press.key == Key::F2
        && !state.on_edit.is_empty()
        && !press.modifiers.ctrl
        && !press.modifiers.alt
    {
        if press.pressed {
            state.on_edit.call(key.clone());
        }
        return true;
    }
    state
        .keyed
        .navigate(key, &press, Navigation::new(RovingLayout::Wrapped))
}

fn typeahead<K: Clone + Eq + Hash + 'static>(state: State<K>, key: &K, text: &str) {
    state
        .keyed
        .typeahead(key, text, |key| state.item.call(key.clone()).label);
}
