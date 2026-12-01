//! A keyed collection of tiles that wrap into rows, as icons in a file manager do: the tree's
//! sibling, with the same props for the same things (`keys`, `item`, `selected`, `menu`,
//! `pastes` and `on_paste`, `on_select`, `on_open`, `on_edit`), and its drags (`reorder`,
//! `on_drag_start`, the api's `drag_over` and `drag_end`).

use std::cell::RefCell;
use std::hash::Hash;

use accesskit::{Node, Role};

use crate::reorder::{Reorder, ReorderGap, ReorderHandle, ReorderItem, ReorderItemHandle};
use crate::roving::{
    CompositeItem, CompositeItemHandle, ItemMenus, Navigation, Roving, RovingLayout, RovingOptions,
    WithMenu, menu_of,
};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{ClipItem, Direction, Key, KeyPress, PointerPress, Pos2, Rect};

/// How far into a tile, from either side, a drop goes beside it rather than into it, where the
/// tile takes a drop into it.
const EDGE_BAND: f32 = 0.25;

/// What a tile says of itself: its accessible name, which typing jumps by, and a description.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TileItem {
    pub label: String,
    pub description: String,
}

/// Where a tile carried over the grid would go: into a tile, or among the tiles after `after`
/// (first with `None`). The tree's `TreeDrop`, without a parent: the grid shows one
/// container's children.
#[derive(Clone, Debug, PartialEq)]
pub enum TileDrop<K> {
    Into(K),
    Among { after: Option<K> },
}

/// The tile a drag is over, and where it would go there, if anywhere.
#[derive(Clone, Debug, PartialEq)]
pub struct TileDragOver<K> {
    pub tile: K,
    pub drop: Option<TileDrop<K>>,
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
    keys: Memo<Vec<K>>,
    spacing: f32,
    on_drag_start: Callback<K>,
    parting: StoredCell<Option<ReorderHandle<K, ()>>>,
    over: Stored<RefCell<Option<TileDragOver<K>>>>,
    settling: StoredCell<bool>,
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

    /// Whether the component is still built: an api kept past it answers nothing.
    pub fn shown(&self) -> bool {
        self.0.settling.try_get().is_some()
    }

    /// A drag at `at` over the grid, or gone with `None`: the tile it is over and where it
    /// would go there, the first of the places `allow` takes. Into a tile it takes, from its
    /// middle (all of it but a quarter at each side); else beside it, after the tile before
    /// on its left half and after it on its right. Given `reorder`, the tiles part where a
    /// drop among them would go. Between tiles, it keeps the last answer.
    pub fn drag_over(
        &self,
        at: Option<Pos2>,
        allow: impl Fn(&TileDrop<K>) -> bool,
    ) -> Option<TileDragOver<K>> {
        let state = self.0;
        state.settling.set(false);
        let Some(at) = at else {
            state.over.value().borrow_mut().take();
            if let Some(parted) = state.parting.get() {
                parted.hover(None);
            }
            return None;
        };
        let keys = state.keys.get_untracked();
        let within = state
            .grid
            .try_get()
            .and_then(|grid| measure(grid).get_untracked().map(|measured| measured.rect))
            .is_some_and(|grid| grid.contains(at));
        let parted = state.parting.get();
        let found = keys.iter().enumerate().find_map(|(index, key)| {
            let rect = tile_rect(state, parted, key)?;
            rect.contains(at).then_some((index, rect))
        });
        let over = match (found, within) {
            (Some((index, rect)), true) => {
                let fraction = (at.x - rect.left()) / rect.width().max(1.0);
                let drop = resolve(&keys, index, fraction, &allow);
                if let Some(parted) = parted {
                    part(&keys, parted, drop.as_ref(), rect.width() + state.spacing);
                }
                Some(TileDragOver {
                    tile: keys[index].clone(),
                    drop,
                })
            }
            // Past the last tile, along its row or below it: after it.
            (None, true) if past_last(&keys, parted, state, at) => {
                let last = keys.last().cloned();
                let drop = Some(TileDrop::Among {
                    after: last.clone(),
                })
                .filter(|drop| allow(drop));
                if let Some(parted) = parted {
                    let size = last
                        .as_ref()
                        .and_then(|last| tile_rect(state, Some(parted), last))
                        .map_or(0.0, |rect| rect.width() + state.spacing);
                    part(&keys, parted, drop.as_ref(), size);
                }
                last.map(|tile| TileDragOver { tile, drop })
            }
            (None, true) => state.over.value().borrow().clone(),
            (_, false) => {
                if let Some(parted) = parted {
                    parted.hover(None);
                }
                None
            }
        };
        *state.over.value().borrow_mut() = over.clone();
        over
    }

    /// The drag is over: the tiles close the gap they parted for it, or, given `settle` (the
    /// drop moved a tile there), keep it open until the keys change.
    pub fn drag_end(&self, settle: bool) {
        let state = self.0;
        state.over.value().borrow_mut().take();
        let Some(parted) = state.parting.get() else {
            return;
        };
        match settle && parted.gap.with_untracked(Option::is_some) {
            true => state.settling.set(true),
            false => parted.hover(None),
        }
    }
}

/// Where a tile rests, before any gap the tiles part for moves it.
fn tile_rect<K: Clone + Eq + Hash + 'static>(
    state: State<K>,
    parted: Option<ReorderHandle<K, ()>>,
    key: &K,
) -> Option<Rect> {
    match parted {
        Some(parted) => parted.resting(key),
        None => Some(measure(state.keyed.node_of(key)?).get_untracked()?.rect),
    }
}

/// Whether `at` is past the last tile: below its row, or on it beyond the tile's right.
fn past_last<K: Clone + Eq + Hash + 'static>(
    keys: &[K],
    parted: Option<ReorderHandle<K, ()>>,
    state: State<K>,
    at: Pos2,
) -> bool {
    let Some(last) = keys.last().and_then(|last| tile_rect(state, parted, last)) else {
        return false;
    };
    at.y >= last.bottom() || (at.y >= last.top() && at.x >= last.right())
}

fn resolve<K: Clone>(
    keys: &[K],
    index: usize,
    fraction: f32,
    allow: &dyn Fn(&TileDrop<K>) -> bool,
) -> Option<TileDrop<K>> {
    let key = &keys[index];
    let into = TileDrop::Into(key.clone());
    let edge = match allow(&into) {
        true => EDGE_BAND,
        false => 0.5,
    };
    let before = TileDrop::Among {
        after: index.checked_sub(1).map(|at| keys[at].clone()),
    };
    let after = TileDrop::Among {
        after: Some(key.clone()),
    };
    let candidates = match fraction {
        fraction if fraction < edge => vec![before, into],
        fraction if fraction > 1.0 - edge => vec![after, into],
        _ => vec![into],
    };
    candidates.into_iter().find(|drop| allow(drop))
}

fn part<K: Clone + Eq + Hash + 'static>(
    keys: &[K],
    parted: ReorderHandle<K, ()>,
    drop: Option<&TileDrop<K>>,
    size: f32,
) {
    let Some(TileDrop::Among { after }) = drop else {
        parted.hover(None);
        return;
    };
    let next = match after {
        None => 0,
        Some(after) => match keys.iter().position(|key| key == after) {
            Some(at) => at + 1,
            None => {
                parted.hover(None);
                return;
            }
        },
    };
    parted.part(Some(ReorderGap {
        before: keys.get(next).cloned(),
        size,
    }));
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
/// A press that travels the drag threshold reports `on_drag_start` and drops its click, so a
/// tile can be carried out without being selected; whoever carries it asks the api's
/// `drag_over` where it would go. Given `reorder`, the tiles part where a drop among them
/// would go, and settle on that spring.
#[component]
pub fn TileGrid<K>(
    #[prop(default = ComponentRef::new())] api: ComponentRef<TileGridApi<K>>,
    keys: Prop<Vec<K>>,
    item: Func<K, TileItem>,
    selected: Prop<Option<K>>,
    #[prop(default = 0.0)] spacing: f32,
    tile_test_id: Option<Func<K, String>>,
    menu: Option<ItemMenus<K>>,
    reorder: Option<Spring>,
    pastes: Option<Func<K, Vec<String>>>,
    on_paste: Callback<(K, ClipItem)>,
    on_select: Callback<K>,
    on_open: Callback<K>,
    on_edit: Callback<K>,
    on_drag_start: Callback<K>,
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
        keys,
        spacing,
        on_drag_start,
        parting: StoredCell::new(None),
        over: store(RefCell::default()),
        settling: StoredCell::new(false),
    };
    api.fill(TileGridApi(state));
    component_accessibility(Node::new(Role::ListBox));
    keyed.listen_pastes(grid, pastes, on_paste);
    // A gap kept open for a drop closes once the keys change to show the tile in it.
    create_effect(move || {
        keys.track();
        if state.settling.replace(false)
            && let Some(parted) = state.parting.get()
        {
            parted.shut();
        }
    });
    let tiles = move |parted: Option<ReorderHandle<K, ()>>| {
        view! {
            <List @node_ref=&grid direction=Direction::Horizontal wrap=true spacing>
                <ForEach value={keys} handle={parted.map(|parted| parted.rows)}>|key: K| {
                    let item = create_memo({ let key = key.clone(); move || item.call(key.clone()) });
                    let shown = view! {
                        <Tile
                            tile_key={key.clone()}
                            item
                            selected={selection.memo(Some(key.clone()))}
                            named={tile_test_id.call(key.clone())}
                            state
                            tile
                        />
                    };
                    match parted {
                        None => shown,
                        Some(parted) => view! {
                            <ReorderItem reorder={parted} item={key}>|_: ReorderItemHandle| {
                                shown
                            }</ReorderItem>
                        },
                    }
                }</ForEach>
            </List>
        }
    };
    let Some(spring) = reorder else {
        return tiles(None);
    };
    // The tiles carried are the host's drag, not the `Reorder`'s: it only parts them.
    view! {
        <Reorder
            value={keys}
            spring
            direction=Direction::Horizontal
            payload={Func::new(|_: K| None::<()>)}
            preview={|_: ()| view! {
                <Frame />
            }}
        >|parted: ReorderHandle<K, ()>| {
            state.parting.set(Some(parted));
            tiles(Some(parted))
        }</Reorder>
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
    let (press_key, typed_key, select_key, open_key, face_key, drag_key) = (
        tile_key.clone(),
        tile_key.clone(),
        tile_key.clone(),
        tile_key.clone(),
        tile_key.clone(),
        tile_key.clone(),
    );
    // Whether the press under way has dragged: its release is then no click.
    let dragged = StoredCell::new(false);
    let carried = move |_: PointerPress| {
        if !dragged.replace(true) {
            state.on_drag_start.call(drag_key.clone());
        }
    };
    let drags = match state.on_drag_start.is_empty() {
        true => Callback::empty(),
        false => Callback::new(carried),
    };
    view! {
        <Interactive on_press={move |_: PointerPress| dragged.set(false)} on_drag={drags}>
            <CompositeItem
                @test_id={named}
                roving={state.keyed}
                item_key={tile_key}
                role=Role::ListBoxOption
                label={move || item.get().label}
                description={move || item.get().description}
                selected={move || Some(selected.get())}
                on_click={move || {
                    if !dragged.replace(false) {
                        choose(state, &select_key);
                    }
                }}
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
        </Interactive>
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
