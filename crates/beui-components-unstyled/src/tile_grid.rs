//! A keyed collection of tiles that wrap into rows, as icons in a file manager do: the tree's
//! sibling, with the same props for the same things (`keys`, `item`, `selected`, `menu`,
//! `pastes` and `on_paste`, `on_select`, `on_open`, `on_edit`).

use std::cell::RefCell;
use std::hash::Hash;

use accesskit::{Node, Role};
use be_lib_stable_hash::HashMap;

use crate::context_menu::ContextMenu;
use crate::tree::{TreeMenu, TreeMenus};
use crate::typeahead::Typeahead;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{ClipItem, Direction, Key, KeyPress, PointerPress, Rect};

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

type Nodes<K> = Stored<RefCell<HashMap<K, NodeRef>>>;

struct State<K: 'static> {
    nodes: Nodes<K>,
    keys: Memo<Vec<K>>,
    item: Func<K, TileItem>,
    focus: Signal<Option<K>>,
    on_select: Callback<K>,
    on_open: Callback<K>,
    on_edit: Callback<K>,
    menu: Option<TreeMenus<K>>,
    typeahead: Stored<RefCell<Typeahead>>,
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
        self.0
            .nodes
            .with(|nodes| nodes.borrow().get(key).and_then(NodeRef::try_get))
    }

    pub fn focused(&self) -> Option<K> {
        self.0.focus.get()
    }

    /// Moves the keyboard focus to the tile of `key`, so a menu can aim a paste at it.
    pub fn focus(&self, key: K) {
        self.0.focus.set(Some(key));
    }

    pub fn node(&self) -> NodeId {
        self.0.grid.get()
    }
}

/// Tiles in rows that wrap, each `tile` builds the face of. One Tab stop, at the focused
/// tile (else the selected, else the first): the arrows move to the next tile along a row
/// and to the nearest one in the row above or below, Home and End to the first and last;
/// typing jumps to the next tile whose label starts with it, as in a tree. A press or Space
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
    menu: Option<TreeMenus<K>>,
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
    let focus = create_signal(None);
    let focused = create_selector(move || focus.get());
    let tab_stop = create_memo(move || {
        let keys = keys.get();
        let present = |key: Option<K>| key.filter(|key| keys.contains(key));
        present(focus.get())
            .or_else(|| present(selected.get()))
            .or_else(|| keys.first().cloned())
    });
    let tab_stops = create_selector(move || tab_stop.get());
    let grid = NodeRef::new();
    let state = State {
        nodes: store(RefCell::default()),
        keys,
        item,
        focus,
        on_select,
        on_open,
        on_edit,
        menu,
        typeahead: store(RefCell::default()),
        grid,
    };
    api.fill(TileGridApi(state));
    component_accessibility(Node::new(Role::ListBox));
    if let Some(pastes) = pastes {
        let formats =
            create_memo(move || focus.get().map(|key| pastes.call(key)).unwrap_or_default());
        beui_view::reactive::on_paste(grid, formats, move |pasted: ClipItem| {
            if let Some(key) = focus.get_untracked() {
                on_paste.call((key, pasted));
            }
        });
    }
    create_effect(move || {
        if state.focus.with(Option::is_none) {
            state.typeahead.value().borrow_mut().clear();
        }
    });
    view! {
        <List @node_ref=&grid direction=Direction::Horizontal wrap=true spacing>
            <ForEach value={keys}>|key: K| {
                let item = create_memo({ let key = key.clone(); move || item.call(key.clone()) });
                view! {
                    <Tile
                        tile_key={key.clone()}
                        item
                        selected={selection.memo(Some(key.clone()))}
                        tab_stop={tab_stops.memo(Some(key.clone()))}
                        focused={focused.memo(Some(key.clone()))}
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
    tab_stop: Memo<bool>,
    focused: Memo<bool>,
    named: String,
    state: State<K>,
    tile: RenderFn<TileHandle<K>, NodeId>,
) -> NodeId
where
    K: Clone + Eq + Hash + 'static,
{
    let accessibility = create_memo(move || {
        let item = item.get();
        let mut node = Node::new(Role::ListBoxOption);
        node.set_label(item.label);
        if !item.description.is_empty() {
            node.set_description(item.description);
        }
        node.set_selected(selected.get());
        node
    });
    component_accessibility(accessibility);
    let built = NodeRef::new();
    let (nodes_key, cleanup_key) = (tile_key.clone(), tile_key.clone());
    state
        .nodes
        .value()
        .borrow_mut()
        .insert(nodes_key, built);
    on_cleanup(move || {
        state
            .nodes
            .try_with(|nodes| nodes.borrow_mut().remove(&cleanup_key));
    });
    let has_focus = create_signal(false);
    let hovered = create_signal(false);
    let active = create_signal(false);
    let face = tile.call(TileHandle {
        key: tile_key.clone(),
        item,
        selected,
        focused: has_focus.read_only(),
        hovered: hovered.read_only(),
        active: active.read_only(),
    });
    let menu = state
        .menu
        .and_then(|menus| Some((menus.menu.call(tile_key.clone())?, menus.style)));
    let content = match menu {
        None => face,
        Some((TreeMenu { items }, style)) => view! {
            <ContextMenu items={items} menu=style>{face}</ContextMenu>
        },
    };
    let (blur_key, press_key, typed_key, select_key, open_key) = (
        tile_key.clone(),
        tile_key.clone(),
        tile_key.clone(),
        tile_key.clone(),
        tile_key.clone(),
    );
    view! {
        <Interactive
            @node_ref=&built
            @test_id={named}
            focusable=true
            tab_stop
            focused
            on_focus_change={move |focused: bool| {
                has_focus.set(focused);
                if focused {
                    state.focus.set(Some(blur_key.clone()));
                } else if state.focus.get_untracked().as_ref() == Some(&blur_key) {
                    state.focus.set(None);
                }
            }}
            on_activate={move || choose(state, &select_key)}
            on_click_at={move |press: PointerPress| match press.clicks >= 2 {
                true => open(state, &open_key),
                false => choose(state, &open_key),
            }}
            on_hover_change={hovered}
            on_active_change={active}
            on_key={move |press: KeyPress| key_press(state, &press_key, press)}
            on_text={move |text: String| typeahead(state, &typed_key, &text)}
        >
            {content}
        </Interactive>
    }
}

fn choose<K: Clone + Eq + Hash + 'static>(state: State<K>, key: &K) {
    state.focus.set(Some(key.clone()));
    state.on_select.call(key.clone());
}

fn open<K: Clone + Eq + Hash + 'static>(state: State<K>, key: &K) {
    state.focus.set(Some(key.clone()));
    match state.on_open.is_empty() {
        true => state.on_select.call(key.clone()),
        false => state.on_open.call(key.clone()),
    }
}

fn key_press<K: Clone + Eq + Hash + 'static>(state: State<K>, key: &K, press: KeyPress) -> bool {
    if press.modifiers.ctrl || press.modifiers.alt {
        return false;
    }
    let keys = state.keys.get_untracked();
    let Some(index) = keys.iter().position(|candidate| candidate == key) else {
        return false;
    };
    let last = keys.len() - 1;
    let moved = match press.key {
        Key::ArrowLeft => index.saturating_sub(1),
        Key::ArrowRight => (index + 1).min(last),
        Key::ArrowUp => beside(state, &keys, index, -1).unwrap_or(index),
        Key::ArrowDown => beside(state, &keys, index, 1).unwrap_or(index),
        Key::Home => 0,
        Key::End => last,
        Key::Enter => {
            if press.pressed {
                open(state, key);
            }
            return true;
        }
        Key::F2 if !state.on_edit.is_empty() => {
            if press.pressed {
                state.on_edit.call(key.clone());
            }
            return true;
        }
        _ => return false,
    };
    if press.pressed {
        state.focus.set(Some(keys[moved].clone()));
    }
    true
}

/// The tile in the row above (`toward` -1) or below (1) the tile at `index` whose middle is
/// nearest its own, as laid out: tiles wrap at whatever width the grid has.
fn beside<K: Clone + Eq + Hash + 'static>(
    state: State<K>,
    keys: &[K],
    index: usize,
    toward: i32,
) -> Option<usize> {
    let rect = |key: &K| -> Option<Rect> {
        let node = state
            .nodes
            .with(|nodes| nodes.borrow().get(key).and_then(NodeRef::try_get))?;
        Some(measure(node).get_untracked()?.rect)
    };
    let from = rect(&keys[index])?;
    let rows = |other: Rect| match toward {
        -1 => other.bottom() <= from.top() + 0.5,
        _ => other.top() >= from.bottom() - 0.5,
    };
    let candidates: Vec<(usize, Rect)> = keys
        .iter()
        .enumerate()
        .filter_map(|(at, key)| Some((at, rect(key)?)))
        .filter(|(_, other)| rows(*other))
        .collect();
    // The nearest row that way, then the tile in it nearest across.
    let row = candidates
        .iter()
        .map(|(_, other)| (other.center().y - from.center().y).abs())
        .fold(f32::INFINITY, f32::min);
    candidates
        .into_iter()
        .filter(|(_, other)| ((other.center().y - from.center().y).abs() - row).abs() < 0.5)
        .min_by(|(_, left), (_, right)| {
            let across = |other: &Rect| (other.center().x - from.center().x).abs();
            across(left).total_cmp(&across(right))
        })
        .map(|(at, _)| at)
}

fn typeahead<K: Clone + Eq + Hash + 'static>(state: State<K>, key: &K, text: &str) {
    let keys = state.keys.get_untracked();
    let Some(index) = keys.iter().position(|candidate| candidate == key) else {
        return;
    };
    let matched = state
        .typeahead
        .value()
        .borrow_mut()
        .matched(text, index, keys.len(), |at| {
            untrack(|| state.item.call(keys[at].clone())).label
        });
    if let Some(matched) = matched {
        state.focus.set(Some(keys[matched].clone()));
    }
}
