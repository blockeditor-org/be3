//! The fluid preview (projects/be3/decisions/beui_drags_are_reachable_places.md): a carried tab or pane chooses
//! among the places the dock's layout offers, each carrying the state after its drop; the
//! dock lays its panes out as that state would and springs between layouts, panels keep the
//! size they were laid out at until the drop commits, and the carried item is drawn the shape
//! of where it would rest, gliding there on release. `DockState` is untouched until then.

use be_lib_motion::SpringMotion;
use beui_components_unstyled::{Settle, use_settle};
use std::rc::Rc;

use be_lib_stable_hash::HashMap;
use beui_components_unstyled::drag_board;
use beui_components_unstyled::{DragPoint, PartingGap, ReorderPlace, row_places};
use beui_view::drag::{Candidate, DragSpec, closest, custom};
use beui_view::measure::window_rect;
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::window::WindowId;
use beui_view::types::{CanvasArrangement, Direction, Modifiers, Pos2, Rect, Vec2};

use beui_dock_state::*;

use super::{
    DockDragged, DockPreviewHandle, EDGE_ZONE, GRAB_OFFSET, OUTER_EDGE, OUTER_EDGE_HELD, State,
    arranged, leaf_key, middle_target, split_key,
};

/// A place a carried tab or pane can land in the dock: the drop, the state it leaves, the
/// surface whose layout offers it, and where the carried item rests there, in that surface's
/// window's points. Two places are the same place when their drops and surfaces are: `after`
/// is the state at the lift, which the preview keeps, while the commit replays `drop` on the
/// state as it is at the release.
#[derive(Clone)]
pub(super) struct DockPlace {
    pub(super) drop: DockDrop,
    pub(super) after: Rc<DockState>,
    pub(super) surface: Option<SurfaceId>,
    pub(super) rest: Option<Rect>,
}

impl PartialEq for DockPlace {
    fn eq(&self, other: &Self) -> bool {
        self.drop == other.drop && self.surface == other.surface
    }
}

/// A dropped tab or pane gliding into where it landed: from where it was drawn last to its
/// rest, in `surface`'s window's points.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Landing {
    surface: SurfaceId,
    dragged: DockDragged,
    from: Rect,
    to: Rect,
}

impl State {
    /// Where a carried tab or pane can land: for each pane of each surface laid out now, a
    /// split on each edge, grouping in its middle, and the places of a group it hosts, each
    /// chosen by a zone (bands along the edges, the middle) that leaves the pane's tab bar to
    /// the bar, a `Reorder` that parts for it. Only places the state admits are offered, so a
    /// locked place opens nothing. A surface's places are reached only where none of the
    /// dock's other windows or dialogs, nor anything else, covers it (`reaches`). With Alt
    /// held the item floats in a window of its own at the pointer, and those are the only
    /// places.
    pub(super) fn spec(&self, dragged: DockDragged, tiles: NodeRef) -> DragSpec<DockPlace> {
        let dock = *self;
        let state = self.state.get_untracked();
        // Topmost window first: of zones holding the pointer, the first listed wins.
        let mut surfaces = state.windows();
        surfaces.reverse();
        surfaces.push(state.main());
        let mut places = Vec::new();
        // The surfaces that offer a place. The topmost surface under the pointer is the one
        // whose places it reaches; over one that offers none (the window a lone tab is
        // carried from) the item floats there, which moves that window.
        let offering: Rc<std::cell::RefCell<Vec<SurfaceId>>> = Rc::default();
        for surface in surfaces {
            let window = self.windows.value().borrow().get(&surface).copied();
            let (node, split) = match window {
                Some(window) => (window, false),
                None if surface == state.main() => (tiles, true),
                None => continue,
            };
            let Some(origin) = node.try_get().and_then(window_rect).map(|rect| rect.min) else {
                continue;
            };
            let mut candidates = Vec::new();
            let mut zones = Zones {
                state: &state,
                dragged,
                surface,
                origin,
                node,
                clip: Rect::EVERYTHING,
                out: &mut candidates,
            };
            // A window of one pane is that pane wherever the pointer is in it, its own bar
            // included, as the pane's own tab bar is the bar's.
            let whole = window.and_then(|window| window.try_get().and_then(window_rect));
            self.zones_in(&mut zones, Tree::Surface(surface), split, whole);
            if candidates.is_empty() {
                continue;
            }
            offering.borrow_mut().push(surface);
            // Before the panes, which a bar at rest is no part of.
            let bars = self.bars_at_rest(&state, dragged, surface, node, origin);
            let candidates = candidates.into_iter().map(DragSpec::from);
            places.push(
                closest(std::iter::once(bars).chain(candidates))
                    .shaped(node)
                    .open_where(move |point| dock.reaches(node, surface, point)),
            );
        }
        let floats = move |anywhere: bool| {
            let offering = Rc::clone(&offering);
            custom(tiles, move |local: Pos2, _| {
                let (window, pos) = dock.open_at(tiles, local)?;
                let topmost = dock.topmost(window, pos);
                let offers = topmost.is_some_and(|top| offering.borrow().contains(&top));
                if window != dock.home() || (!anywhere && offers) {
                    return None;
                }
                let area = dock.rect.get_untracked();
                let origin = pos - area.min.to_vec2() - GRAB_OFFSET;
                let origin =
                    untrack(|| dock.clamped_origin(Rect::from_min_size(origin, FLOATING_SIZE)));
                let state = dock.state.get_untracked();
                dock.place(&state, dragged, DockDrop::Window { pos: origin }, None)
            })
        };
        // Over no surface of the home window, or a surface offering no place, the item floats
        // in a window of its own there; listed last, so every surface's places come first.
        places.push(floats(false));
        closest(places).when_held(Modifiers::ALT, floats(true))
    }

    /// Among the tabs of the bars of `surface` where they were when `dragged` was lifted, for as
    /// long as the panes have parted and taken the bar from there: one carried up out of its
    /// pane's top edge reaches the bar it is over, not another that did not move. A bar in its
    /// place takes what is over it itself (`Reorder`).
    fn bars_at_rest(
        &self,
        state: &DockState,
        dragged: DockDragged,
        surface: SurfaceId,
        node: NodeRef,
        origin: Pos2,
    ) -> DragSpec<DockPlace> {
        let dock = *self;
        let local = -origin.to_vec2();
        let handles = self.handles.get_untracked();
        let shown: Vec<LeafId> = self.bars.value().borrow().keys().copied().collect();
        let bars: Vec<_> = (shown.into_iter())
            .filter(|leaf| state.surface_of(*leaf) == Some(surface))
            .filter_map(|leaf| {
                let rect = self.bar_rect(leaf)?.translate(local);
                let along = match state.is_vertical(leaf) {
                    true => Direction::Vertical,
                    false => Direction::Horizontal,
                };
                let span = |entry: Entry| {
                    let tab = *state.entry_tabs(entry).first()?;
                    let tab = handles.get(&tab)?.0.try_get().and_then(window_rect)?;
                    let tab = tab.translate(local);
                    let [from, to] = [tab.min, tab.max].map(|end| along.main(end.to_vec2()));
                    Some((entry, (from, to)))
                };
                let entries = state.entries(leaf);
                let spans: Vec<_> = entries.iter().copied().filter_map(span).collect();
                let own = match dragged {
                    DockDragged::Entry(entry) => Some(entry),
                    _ => None,
                };
                let places = row_places(&spans, own.as_ref(), |onto| {
                    self.bar_takes_into(leaf, dragged, *onto)
                });
                let at = |entry: Entry| entries.iter().position(|held| *held == entry);
                let places = places.into_iter().filter_map(|(place, span)| {
                    let drop = match place {
                        ReorderPlace::Into(onto) => {
                            let index = at(onto)?;
                            DockDrop::Group { leaf, index }
                        }
                        ReorderPlace::After(after) => {
                            let index = match after {
                                Some(after) => at(after)? + 1,
                                None => 0,
                            };
                            DockDrop::Tab { leaf, index }
                        }
                    };
                    Some((span, drop))
                });
                Some((leaf, rect, along, places.collect::<Vec<_>>()))
            })
            .collect();
        custom(node, move |local: Pos2, point| {
            let (leaf, _, along, places) = bars.iter().find(|(_, bar, ..)| bar.contains(local))?;
            let there = dock.bar_rect(*leaf);
            if there.is_some_and(|bar| bar.contains(point.pos)) {
                return None;
            }
            let at = along.main(local.to_vec2());
            let mut over = places.iter();
            let (_, drop) = over.find(|((from, to), _)| (*from..*to).contains(&at))?;
            let drop = *drop;
            dock.carried_out(&dock.state.get_untracked(), dragged, drop, Some(surface))
        })
    }

    /// The places of `tree`'s panes. Where a pane's page has places of its own (the panes of a group
    /// it hosts, or beside its tab's only document), the splits of the pane itself are the thin
    /// outer edge of the page, and all of those lie within it.
    fn zones_in(&self, zones: &mut Zones, tree: Tree, split: bool, whole: Option<Rect>) {
        let Some(area) = self.pane_rect(tree) else {
            return;
        };
        let layout = self.layout_tree(zones.state, tree, area);
        let alone = layout.leaves.len() == 1;
        let around = zones.clip;
        for (leaf, rect) in layout.leaves {
            let rect = whole.filter(|_| alone).unwrap_or(rect);
            let page = self.page_of(zones.state, leaf, rect).intersect(around);
            let first = zones.out.len();
            if split {
                let split = |side| DockDrop::Split { leaf, side };
                self.edges(zones, split, page, Depth::Outer);
            }
            if zones.out.len() > first {
                let [across, down] = [page.width(), page.height()].map(outer_edge);
                zones.clip = page.expand2(-Vec2::new(across, down));
            }
            let inside = zones.out.len();
            let hosted = zones.state.active_entry(leaf).and_then(Entry::group);
            if let Some(group) = hosted {
                self.zones_in(zones, Tree::Group(group), true, None);
            }
            let index = zones.state.active_index(leaf);
            let beside = zones.out.len();
            let within = |side| DockDrop::Within { leaf, index, side };
            self.edges(zones, within, page, Depth::Inner);
            zones.clip = around;
            let lonely = zones.out.len() == inside;
            if lonely {
                zones.out.truncate(first);
            }
            let pinned = hosted.is_some_and(|group| zones.state.is_pinned(group));
            if split && (lonely || pinned && zones.out.len() == beside) {
                let split = |side| DockDrop::Split { leaf, side };
                self.edges(zones, split, page, Depth::Inner);
            }
            let body = self.body_of(zones.state, leaf, rect);
            self.zone(zones, middle_target(zones.state, leaf), body, None);
        }
    }

    /// The places on `page`'s four edges, as deep as `depth`.
    fn edges(&self, zones: &mut Zones, drop: impl Fn(Side) -> DockDrop, page: Rect, depth: Depth) {
        for side in SIDES {
            let length = side.direction().main(page.size());
            let reach = match depth {
                Depth::Outer => outer_edge(length),
                Depth::Inner => length * EDGE_ZONE,
            };
            let held = matches!(depth, Depth::Outer).then(|| {
                let next = (reach + length * EDGE_ZONE) / 2.0;
                band(page, side, OUTER_EDGE_HELD.min(next))
            });
            let edge = Edge { side, page, held };
            self.zone(zones, drop(side), band(page, side, reach), Some(edge));
        }
    }

    /// What a pane shows under its row of tabs, and under those of the panes it holds.
    fn page_of(&self, state: &DockState, leaf: LeafId, rect: Rect) -> Rect {
        let body = self.body_of(state, leaf, rect);
        let hosted = state.active_entry(leaf).and_then(Entry::group);
        let inner = hosted.and_then(|group| {
            let tree = Tree::Group(group);
            let layout = self.layout_tree(state, tree, self.pane_rect(tree)?);
            let pages = layout.leaves.into_iter();
            pages
                .map(|(leaf, rect)| self.page_of(state, leaf, rect))
                .reduce(|all, page| all.union(page))
        });
        inner.map_or(body, |inner| {
            body.intersect(Rect::from_min_max(inner.min, body.max))
        })
    }

    /// A pane without its tab bar, which is the bar's to part for a carried tab.
    fn body_of(&self, state: &DockState, leaf: LeafId, rect: Rect) -> Rect {
        let Some(bar) = self.bar_rect(leaf) else {
            return rect;
        };
        let mut body = rect;
        match state.is_vertical(leaf) {
            true if bar.right() > body.left() && bar.right() < body.right() => {
                body.min.x = bar.right();
            }
            true => {}
            false => body.min.y = body.min.y.max(bar.bottom()).min(body.max.y),
        }
        body
    }

    /// A place chosen in `zone`; an edge's only where the pointer is nearer its side of the page
    /// than any other, in proportion, so each corner splits along its diagonal.
    fn zone(&self, zones: &mut Zones, drop: DockDrop, zone: Rect, edge: Option<Edge>) {
        let zone = zone.intersect(zones.clip);
        if zone.width() <= 0.0 || zone.height() <= 0.0 {
            return;
        }
        let Some(place) = self.place(zones.state, zones.dragged, drop, Some(zones.surface)) else {
            return;
        };
        let rest = place.rest.unwrap_or(zone);
        let label = self.place_label(zones.state, &place);
        let local = -zones.origin.to_vec2();
        let mut candidate = Candidate::new(place, rest.translate(local), zones.node)
            .zoned(zone.translate(local))
            .labelled(label);
        if let Some(Edge { side, page, held }) = edge {
            candidate = candidate.nearest_edge(side, page.translate(local));
            if let Some(held) = held {
                candidate = candidate.held_in(held.translate(local));
            }
        }
        zones.out.push(candidate);
    }

    /// What a screen reader says for a place: "beside all tabs, left of Files", "with Files".
    fn place_label(&self, state: &DockState, place: &DockPlace) -> String {
        let named = |leaf: LeafId| self.shown_title(state, leaf);
        let sides = |side: Side| match side {
            Side::Left => "left of",
            Side::Right => "right of",
            Side::Above => "above",
            Side::Below => "below",
        };
        match place.drop {
            DockDrop::Split { leaf, side } => {
                let beside = format!("{} {}", sides(side), self.shown_title(&place.after, leaf));
                match Around::of(state, leaf) {
                    Around::Tabs => format!("beside all tabs, {beside}"),
                    Around::Tab => format!("in this tab, {beside}"),
                    Around::Dock => beside,
                }
            }
            DockDrop::Within { leaf, side, .. } => {
                format!("in this tab, {} {}", sides(side), named(leaf))
            }
            DockDrop::Group { leaf, .. } => format!("with {}", named(leaf)),
            DockDrop::Tab { leaf, .. } => format!("in {}", named(leaf)),
            DockDrop::Window { .. } => "in a window of its own".to_owned(),
        }
    }

    fn shown_title(&self, state: &DockState, leaf: LeafId) -> String {
        state
            .active_entry(leaf)
            .map(|entry| self.entry_title(entry))
            .unwrap_or_else(|| "the empty pane".to_owned())
    }

    /// The place `drop` is for `dragged`, if the state admits it there and it changes
    /// anything: the state after it and where the item rests in it.
    pub(super) fn place(
        &self,
        state: &DockState,
        dragged: DockDragged,
        drop: DockDrop,
        surface: Option<SurfaceId>,
    ) -> Option<DockPlace> {
        let place = self.carried_out(state, dragged, drop, surface)?;
        (*place.after != *state).then_some(place)
    }

    /// The place `drop` is for `dragged`, if the state admits it there.
    fn carried_out(
        &self,
        state: &DockState,
        dragged: DockDragged,
        drop: DockDrop,
        surface: Option<SurfaceId>,
    ) -> Option<DockPlace> {
        let admitted = match dragged {
            DockDragged::Entry(entry) => {
                !drop
                    .leaf()
                    .is_some_and(|leaf| state.contains_leaf(entry, leaf))
                    && state.admits(entry, drop)
            }
            DockDragged::Pane(leaf) => state.admits_leaf(leaf, drop),
            DockDragged::Bar(_) => false,
        };
        if !admitted {
            return None;
        }
        let mut after = state.clone();
        let moved = match dragged {
            DockDragged::Entry(entry) => {
                after.drop_entry(entry, drop);
                entry
            }
            DockDragged::Pane(leaf) => {
                let shown = state.active_entry(leaf);
                after.drop_leaf(leaf, drop);
                shown?
            }
            DockDragged::Bar(_) => return None,
        };
        let rest = after
            .locate(moved)
            .and_then(|(leaf, _)| self.rect_after(&after, leaf, 0));
        Some(DockPlace {
            drop,
            after: Rc::new(after),
            surface,
            rest,
        })
    }

    /// Where `leaf` is laid out in `after`, in its window's points: in the area its tree is
    /// drawn in now, or, for a group the drop makes, in the pane that will host it.
    fn rect_after(&self, after: &DockState, leaf: LeafId, depth: usize) -> Option<Rect> {
        let tree = after.tree_of(leaf)?;
        let area = match tree {
            Tree::Surface(surface) => self.pane_rect(tree).or_else(|| {
                let rect = after.window_rect(surface)?;
                Some(rect.translate(self.rect.get_untracked().min.to_vec2()))
            })?,
            Tree::Group(group) => match self.pane_rect(tree) {
                Some(area) => area,
                None if depth < 8 => {
                    let (host, _) = after.locate(Entry::Group(group))?;
                    let rect = self.rect_after(after, host, depth + 1)?;
                    self.body_after(host, rect)
                }
                None => return None,
            },
        };
        self.layout_tree(after, tree, area).leaf_rect(leaf)
    }

    /// `rect`, where `leaf` would lie, without the row of tabs it has now.
    fn body_after(&self, leaf: LeafId, rect: Rect) -> Rect {
        let state = self.state.get_untracked();
        let now = state.tree_of(leaf).and_then(|tree| {
            let area = self.pane_rect(tree)?;
            self.layout_tree(&state, tree, area).leaf_rect(leaf)
        });
        let Some(now) = now else {
            return rect;
        };
        let body = self.body_of(&state, leaf, now);
        Rect::from_min_max(
            rect.min + (body.min - now.min),
            rect.max + (body.max - now.max),
        )
    }

    /// Whether `point` reaches the places of `surface`, laid out relative to `node`: it is
    /// the topmost of the dock's surfaces holding the point (`topmost`).
    fn reaches(&self, node: NodeRef, surface: SurfaceId, point: DragPoint) -> bool {
        let Some(id) = node.try_get() else {
            return false;
        };
        let Some((placed, scale)) = beui_view::drag::space().placed(id) else {
            return false;
        };
        let local = Pos2::ZERO + (point.pos - placed.min) / scale.max(f32::EPSILON);
        self.open_at(node, local)
            .is_some_and(|(window, pos)| self.topmost(window, pos) == Some(surface))
    }

    /// Of the dock's surfaces in `window` (its main tiles and its windows), the topmost
    /// holding `pos`, if nothing but the dock's own layers covers it there. A dock dialog
    /// covers nothing: a tab carried over its own window's Save-as reaches what is under it.
    fn topmost(&self, window: WindowId, pos: Pos2) -> Option<SurfaceId> {
        let state = self.state.get_untracked();
        let surfaces: Vec<(NodeId, SurfaceId)> = state
            .surfaces()
            .into_iter()
            .filter_map(|surface| {
                let window = self.windows.value().borrow().get(&surface).copied();
                let node = window.or_else(|| {
                    self.panes
                        .value()
                        .borrow()
                        .get(&Tree::Surface(surface))
                        .copied()
                })?;
                Some((node.try_get()?, surface))
            })
            .collect();
        let ours: Vec<NodeId> = surfaces
            .iter()
            .map(|(node, _)| *node)
            .chain(
                self.dialog_layers
                    .value()
                    .borrow()
                    .values()
                    .filter_map(NodeRef::try_get),
            )
            .collect();
        stacked_at(&ours, window, pos)
            .into_iter()
            .find_map(|stacked| {
                let (_, surface) = surfaces.iter().find(|(node, _)| *node == stacked)?;
                window_rect(stacked)
                    .is_some_and(|rect| rect.contains(pos))
                    .then_some(*surface)
            })
    }

    /// `node` and the dock's windows and dialogs: the layers a place in `node` may be under
    /// and still be reached.
    fn ours(&self, node: NodeId) -> Vec<NodeId> {
        std::iter::once(node)
            .chain(
                self.windows
                    .value()
                    .borrow()
                    .values()
                    .chain(self.dialog_layers.value().borrow().values())
                    .filter_map(NodeRef::try_get),
            )
            .collect()
    }

    /// The window and the point in its layout of `local`, a point in `node`, if no layer
    /// but the dock's own windows and dialogs covers it there and it is over `node`, one of
    /// those or what the bars leave of one of the dock's displays.
    fn open_at(&self, node: NodeRef, local: Pos2) -> Option<(WindowId, Pos2)> {
        let node = node.try_get()?;
        let rect = window_rect(node)?;
        let pos = rect.min + local.to_vec2();
        let window = window_of(node);
        // `ours` may hold nodes of host-opened windows too: `stacked_at` keeps only those
        // in `window`.
        let stacked = stacked_at(&self.ours(node), window, pos);
        // A floating window may reach past the tiles: a point over it counts too.
        let over = |node: NodeId| window_rect(node).is_some_and(|rect| rect.contains(pos));
        let on_dock = pos - self.rect.get_untracked().min.to_vec2();
        let on_display = || {
            untrack(|| self.grounds())
                .iter()
                .any(|ground| ground.contains(on_dock))
        };
        let open = !stacked.is_empty()
            && (rect.contains(pos) || on_display() || stacked.iter().any(|node| over(*node)));
        open.then_some((window, pos))
    }

    /// The state the dock is drawn as while a carry of its own is over a place: the state
    /// after the drop there; tracked.
    pub(super) fn previewed(&self) -> Option<Rc<DockState>> {
        self.carried()?;
        self.over
            .get()
            .and_then(|over| over.get())
            .or_else(|| self.bar_place.get())
            .map(|place| place.after)
    }

    /// How `leaf`'s page parts for a carried tab or pane over a place beside the only document its
    /// tab holds; tracked.
    pub(super) fn parted_within(&self, leaf: LeafId) -> Option<DockShape> {
        self.carried()?;
        let place = self.over.get()?.get()?;
        let DockDrop::Within { leaf: at, side, .. } = place.drop else {
            return None;
        };
        let group = (place.after.active_entry(leaf).filter(|_| at == leaf))?.group()?;
        // The page stands for the pane that would hold it.
        let mut shape = tree_shape(&place.after, Tree::Group(group))?;
        if let DockShape::Split { first, second, .. } = &mut shape {
            let stays = match side.leads() {
                true => second,
                false => first,
            };
            **stays = DockShape::Leaf(leaf);
        }
        Some(shape)
    }

    /// The place of `dragged` in the tab `onto` of `leaf`'s row.
    pub(super) fn place_into(
        &self,
        leaf: LeafId,
        dragged: DockDragged,
        onto: Entry,
    ) -> Option<DockPlace> {
        let state = self.state.get_untracked();
        let mut entries = state.entries(leaf).into_iter();
        let index = entries.position(|entry| entry == onto)?;
        let surface = state.surface_of(leaf);
        self.place(&state, dragged, DockDrop::Group { leaf, index }, surface)
    }

    /// Parts the dock too while `leaf`'s tab bar parts for a carried tab or pane from
    /// elsewhere, or takes one into a tab, as dropping it there would leave the dock (its old pane
    /// closing).
    pub(super) fn part_for_bar(
        &self,
        leaf: LeafId,
        gap: Memo<Option<PartingGap<Entry>>>,
        into: Memo<Option<Entry>>,
    ) {
        let dock = *self;
        let before = create_memo(move || gap.with(|gap| gap.as_ref().map(|gap| gap.before)));
        create_effect(move || {
            let into = into.get().and_then(|onto| {
                let dragged = dock.carried()?;
                untrack(|| dock.place_into(leaf, dragged, onto))
            });
            let place = into.or_else(|| {
                let before = before.get()?;
                let dragged = dock.carried()?;
                untrack(|| {
                    let state = dock.state.get_untracked();
                    let entries = state.entries(leaf);
                    let index = before
                        .and_then(|before| entries.iter().position(|entry| *entry == before))
                        .unwrap_or(entries.len());
                    let surface = state.surface_of(leaf);
                    dock.place(&state, dragged, DockDrop::Tab { leaf, index }, surface)
                })
            });
            let ours = |held: &Option<DockPlace>| {
                held.as_ref().and_then(|held| held.drop.leaf()) == Some(leaf)
            };
            match place {
                Some(place) => dock.bar_place.set(Some(place)),
                None if dock.bar_place.with_untracked(ours) => dock.bar_place.set(None),
                None => {}
            }
        });
        on_cleanup(move || {
            if dock.bar_place.is_alive()
                && dock
                    .bar_place
                    .with_untracked(|held| held.as_ref().and_then(|held| held.drop.leaf()))
                    == Some(leaf)
            {
                dock.bar_place.set(None);
            }
        });
    }

    /// Drops `dragged` on `place`, and glides it there from where it was drawn.
    pub(super) fn commit_drop(&self, dragged: DockDragged, place: DockPlace) {
        let drawn = self.ghost_at.get();
        self.ghost_at.set(None);
        if let (Some(surface), Some(to), Some((at, from))) = (place.surface, place.rest, drawn)
            && at == surface
        {
            self.landing.set(Some(Landing {
                surface,
                dragged,
                from,
                to,
            }));
        }
        let moving = match dragged {
            DockDragged::Entry(entry) => self.focus_moving_with(entry),
            _ => None,
        };
        self.edit(|state| {
            match dragged {
                DockDragged::Entry(entry) => state.drop_entry(entry, place.drop),
                DockDragged::Pane(leaf) => state.drop_leaf(leaf, place.drop),
                DockDragged::Bar(_) => {}
            }
            self.keyboard_follows_move(state, moving);
        });
    }

    /// The words a place is shown with: which of the two depths of a page it is, or the tab a drop
    /// in its middle groups with, unless that only joins the row of a pane inside a tab.
    pub(super) fn says(&self, dragged: DockDragged, place: &DockPlace) -> Option<String> {
        let state = self.state.get_untracked();
        match place.drop {
            DockDrop::Split { leaf, .. } => match Around::of(&state, leaf) {
                Around::Tabs => Some("Beside all tabs".to_owned()),
                Around::Tab => {
                    let beside = self.shown_title(&place.after, leaf);
                    Some(format!("In this tab, beside {beside}"))
                }
                Around::Dock => None,
            },
            DockDrop::Within { leaf, .. } => {
                let beside = self.shown_title(&state, leaf);
                Some(format!("In this tab, beside {beside}"))
            }
            DockDrop::Group { leaf, index } => {
                let onto = state.entries(leaf).get(index).copied()?;
                let moved = match dragged {
                    DockDragged::Entry(entry) => entry,
                    DockDragged::Pane(pane) => state.active_entry(pane)?,
                    DockDragged::Bar(_) => return None,
                };
                let (landed, _) = place.after.locate(moved)?;
                (landed != leaf).then(|| format!("Group with {}", self.entry_title(onto)))
            }
            DockDrop::Tab { .. } | DockDrop::Window { .. } => None,
        }
    }
}

/// What a pane is a part of, which a split of it is said to be in.
enum Around {
    /// The outer dock, whose panes hold rows of tabs.
    Tabs,
    /// A tab of several documents.
    Tab,
    /// The dock of one document.
    Dock,
}

impl Around {
    fn of(state: &DockState, leaf: LeafId) -> Self {
        match state.tree_of(leaf) {
            Some(Tree::Group(group)) if state.is_pinned(group) => Self::Dock,
            Some(Tree::Group(_)) => Self::Tab,
            _ => Self::Tabs,
        }
    }
}

const SIDES: [Side; 4] = [Side::Left, Side::Right, Side::Above, Side::Below];

/// What gathering a surface's places carries along.
struct Zones<'a> {
    state: &'a DockState,
    dragged: DockDragged,
    surface: SurfaceId,
    origin: Pos2,
    node: NodeRef,
    /// The part of the window its places are chosen in.
    clip: Rect,
    out: &'a mut Vec<Candidate<DockPlace>>,
}

/// One edge of a page as a place: the pointer must be nearest it, and holds it in `held` once there.
struct Edge {
    side: Side,
    page: Rect,
    held: Option<Rect>,
}

/// How deep the places on a page's edge are: beside all tabs, around the page's own places, or its
/// own.
#[derive(Clone, Copy)]
enum Depth {
    Outer,
    Inner,
}

/// How deep the outer edge of a page this long is: never so deep that it leaves no page edge.
fn outer_edge(length: f32) -> f32 {
    OUTER_EDGE.min(length * EDGE_ZONE / 2.0)
}

/// The band `reach` deep along `rect`'s `side`.
fn band(rect: Rect, side: Side, reach: f32) -> Rect {
    let mut band = rect;
    match side {
        Side::Left => band.max.x = (rect.min.x + reach).min(rect.max.x),
        Side::Right => band.min.x = (rect.max.x - reach).max(rect.min.x),
        Side::Above => band.max.y = (rect.min.y + reach).min(rect.max.y),
        Side::Below => band.min.y = (rect.max.y - reach).max(rect.min.y),
    }
    band
}

/// How far each side of a pane's rect is drawn from where its layout puts it, and how fast
/// that changes, as a spring pulls it home.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(super) struct Moving {
    /// Its left, top, right and bottom sides.
    sides: [SpringMotion; 4],
}

impl Moving {
    /// Drawn `min` and `max` from where its layout puts its corners, at rest.
    fn from(min: Vec2, max: Vec2) -> Self {
        Self {
            sides: [min.x, min.y, max.x, max.y].map(|side| SpringMotion::new(side, 0.0)),
        }
    }

    /// Set out for a new place, drawn `min` and `max` from it, keeping the speed it had.
    fn retarget(mut self, min: Vec2, max: Vec2) -> Self {
        for (side, displacement) in self.sides.iter_mut().zip([min.x, min.y, max.x, max.y]) {
            side.retarget(displacement);
        }
        self
    }

    fn step(&mut self, settle: Settle, seconds: f32) -> bool {
        let mut moving = false;
        for side in &mut self.sides {
            moving |= settle.advance(side, seconds);
        }
        moving
    }

    fn apply(&self, rect: Rect) -> Rect {
        let [left, top, right, bottom] = self.sides.map(|side| side.displacement);
        Rect::from_min_max(
            rect.min + Vec2::new(left, top),
            rect.max + Vec2::new(right, bottom),
        )
    }
}

/// A tree canvas's panes and splitters springing from where they are drawn to where the
/// layout it shows puts them: the real one, or the one a carried item's place would leave.
#[derive(Clone, Copy)]
pub(super) struct Parting {
    moving: Signal<Rc<HashMap<u64, Moving>>>,
    /// What the last layout drew, and the area it drew in.
    drawn: Stored<std::cell::RefCell<(Rect, HashMap<u64, Rect>)>>,
    /// The layout they are in, and the one they part to.
    shape: Memo<Option<DockShape>>,
    target: Memo<Option<DockShape>>,
    /// The width of a splitter, and how far it is reached from.
    splitters: (f32, f32),
    /// How much larger each item comes to rest than the last layout drew it, for the growth of
    /// the pane around them that it was asked under.
    grows: Grows,
    /// The pane its tree is in, of a tree around it.
    within: Stored<Option<Springing>>,
    frames: Animation,
}

type Grows = Stored<std::cell::RefCell<Option<(Vec2, HashMap<u64, Vec2>)>>>;

/// The pane a part of the dock is built in, by which the part knows how far that is from its size
/// at rest.
#[derive(Clone, Copy)]
pub(super) struct Springing {
    parting: Parting,
    leaf: LeafId,
}

impl Springing {
    pub(super) fn new(parting: Parting, leaf: LeafId) -> Self {
        Self { parting, leaf }
    }

    /// How much larger the pane comes to rest than the layout under way draws it, which laid the
    /// pane out before what is in it.
    fn grows(&self) -> Vec2 {
        self.parting.grows(super::leaf_key(self.leaf))
    }
}

impl Parting {
    fn new(
        shape: Memo<Option<DockShape>>,
        target: Memo<Option<DockShape>>,
        splitters: (f32, f32),
    ) -> Self {
        let settle = use_settle();
        let moving = create_signal(Rc::new(HashMap::<u64, Moving>::default()));
        let frames = create_animation(
            move |frame| {
                let seconds = frame.delta.as_secs_f32();
                let mut next = (*moving.get_untracked()).clone();
                next.retain(|_, moved| moved.step(settle, seconds));
                let more = !next.is_empty();
                moving.set(Rc::new(next));
                more
            },
            move || {
                if moving.is_alive() {
                    moving.set(Rc::default());
                }
            },
        );
        Self {
            moving,
            drawn: store(std::cell::RefCell::new((Rect::ZERO, HashMap::default()))),
            shape,
            target,
            splitters,
            grows: store(std::cell::RefCell::default()),
            within: store(use_context()),
            frames,
        }
    }

    /// The springs now; tracked, so the arrangement over them follows each frame.
    fn moving(&self) -> Rc<HashMap<u64, Moving>> {
        self.moving.get()
    }

    /// The layout changed to `target` (or back to `shape`'s): each item springs from where
    /// it was drawn. A pane that only exists after the drop grows out of its edge.
    fn part(&self, shape: Option<&DockShape>, target: Option<&DockShape>) {
        let Some(shape) = shape else {
            return;
        };
        let (area, drawn) = self.drawn.with(|drawn| drawn.borrow().clone());
        if area.width() <= 0.0 && area.height() <= 0.0 {
            return;
        }
        let laid = targets(shape, target, area, self.splitters);
        let grown = target.map(|target| edges(target, &|leaf| shape.leaves().contains(&leaf)));
        let mut next = HashMap::<u64, Moving>::default();
        for (key, rect) in laid {
            let from = drawn.get(&key).copied().or_else(|| {
                grown
                    .as_ref()?
                    .get(&key)
                    .map(|(direction, first)| collapsed(rect, *direction, *first))
            });
            let Some(from) = from else {
                continue;
            };
            let speed = self
                .moving
                .with_untracked(|moving| moving.get(&key).copied())
                .unwrap_or_default();
            let (min, max) = (from.min - rect.min, from.max - rect.max);
            // An item already where the new layout puts it stays there; one still away
            // keeps the speed it had, so a change of place mid-flight bends its path, and
            // may pass its new place once.
            if min == Vec2::ZERO && max == Vec2::ZERO {
                continue;
            }
            next.insert(key, speed.retarget(min, max));
        }
        self.moving.set(Rc::new(next));
        self.frames.start();
    }

    /// Where the items are drawn in `area`: where `target` (else `shape`) lays them out,
    /// displaced by their springs; what is drawn is kept for the next change.
    fn arrange(
        &self,
        shape: &DockShape,
        target: Option<&DockShape>,
        moving: &HashMap<u64, Moving>,
        area: Rect,
    ) -> Vec<(u64, Rect)> {
        let drawn: Vec<(u64, Rect)> = targets(shape, target, area, self.splitters)
            .into_iter()
            .map(|(key, rect)| match moving.get(&key) {
                Some(moved) => (key, moved.apply(rect)),
                None => (key, rect),
            })
            .collect();
        self.grows.with(|held| *held.borrow_mut() = None);
        self.drawn.with(|held| {
            *held.borrow_mut() = (area, drawn.iter().copied().collect());
        });
        drawn
    }

    /// How much larger the item `key` comes to rest than the last layout drew it. The pane around
    /// the items may come to grow otherwise without their being laid out again, as when a carry
    /// ends, so it is asked each time.
    fn grows(&self, key: u64) -> Vec2 {
        let around = self
            .within
            .with(|within| within.map_or(Vec2::ZERO, |within| within.grows()));
        if around == Vec2::ZERO && self.moving.with_untracked(|moving| moving.is_empty()) {
            return Vec2::ZERO;
        }
        self.grows.with(|held| {
            let mut held = held.borrow_mut();
            let (_, grown) = match held.take() {
                Some(asked) if asked.0 == around => held.insert(asked),
                _ => held.insert((around, self.grown(around))),
            };
            grown.get(&key).copied().unwrap_or_default()
        })
    }

    fn grown(&self, around: Vec2) -> HashMap<u64, Vec2> {
        let Some(shape) = self.shape.get_untracked() else {
            return HashMap::default();
        };
        let target = self.target.get_untracked();
        self.drawn.with(|drawn| {
            let (area, drawn) = &*drawn.borrow();
            let area = Rect::from_min_size(area.min, area.size() + around);
            targets(&shape, target.as_ref(), area, self.splitters)
                .into_iter()
                .filter_map(|(key, rests)| Some((key, rests.size() - drawn.get(&key)?.size())))
                .collect()
        })
    }
}

/// How a tree's canvas is arranged: as `shape`, or while it has one as `target`, springing between
/// the two. While it does, the dock counts it as moving.
pub(super) fn parted(
    dock: State,
    shape: Memo<Option<DockShape>>,
    target: Memo<Option<DockShape>>,
) -> (Parting, Memo<Option<CanvasArrangement>>) {
    let parting = Parting::new(shape, target, (dock.thickness, dock.reach));
    let moves = dock.counts_moving();
    create_effect_on_change(
        move || (shape.get(), target.get()),
        move |(shape, target), (_, was)| {
            if target.is_some() || was.is_some() {
                parting.part(shape.as_ref(), target.as_ref());
            }
        },
    );
    // Parted, it counts as moving until its panes have sprung back, with no moment between in
    // which nothing would seem to move.
    let springs = create_memo(move || !parting.moving().is_empty());
    create_effect_on(
        move || (target.with(Option::is_some), springs.get()),
        move |&(parted, springs), _| moves(parted || springs),
    );
    let arrangement = create_memo(move || {
        let shape = shape.get()?;
        let target = target.get();
        let moving = parting.moving();
        Some(CanvasArrangement::new(move |size| {
            parting.arrange(
                &shape,
                target.as_ref(),
                &moving,
                Rect::from_min_size(Pos2::ZERO, size),
            )
        }))
    });
    (parting, arrangement)
}

/// Where each pane and splitter of `shape` lies in `area` once laid out as `target`: a pane
/// that would close shrinks into its edge away from the neighbour that takes its room, a
/// splitter that would go goes with it, and a pane only `target` has is laid out too, though
/// nothing draws it until the drop makes it. One pass over each shape.
fn targets(
    shape: &DockShape,
    target: Option<&DockShape>,
    area: Rect,
    (thickness, reach): (f32, f32),
) -> Vec<(u64, Rect)> {
    let Some(target) = target else {
        return arranged(shape, area, thickness, reach);
    };
    let mut out = arranged(target, area, thickness, reach);
    let shown: HashMap<u64, ()> = out.iter().map(|(key, _)| (*key, ())).collect();
    let here = shape.layout(area, thickness);
    let gone = edges(shape, &|leaf| !shown.contains_key(&leaf_key(leaf)));
    for (leaf, rect) in here.leaves {
        let key = leaf_key(leaf);
        if shown.contains_key(&key) {
            continue;
        }
        let shrunk = match gone.get(&key) {
            Some((direction, first)) => collapsed(rect, *direction, *first),
            None => Rect::from_center_size(rect.center(), Vec2::ZERO),
        };
        out.push((key, shrunk));
    }
    for splitter in here.splitters {
        let key = split_key(splitter.id);
        if shown.contains_key(&key) {
            continue;
        }
        out.push((
            key,
            Rect::from_center_size(splitter.handle.center(), Vec2::ZERO),
        ));
    }
    out
}

/// Of `shape`'s panes that `pick` picks and that sit directly in a split, which way that
/// split runs and whether the pane is its first: the edge it shrinks into or grows out of,
/// away from its neighbour.
fn edges(shape: &DockShape, pick: &dyn Fn(LeafId) -> bool) -> HashMap<u64, (Direction, bool)> {
    fn walk(
        shape: &DockShape,
        pick: &dyn Fn(LeafId) -> bool,
        out: &mut HashMap<u64, (Direction, bool)>,
    ) {
        let DockShape::Split {
            direction,
            first,
            second,
            ..
        } = shape
        else {
            return;
        };
        for (child, is_first) in [(first, true), (second, false)] {
            match child.as_ref() {
                DockShape::Leaf(leaf) if pick(*leaf) => {
                    out.insert(leaf_key(*leaf), (*direction, is_first));
                }
                DockShape::Leaf(_) => {}
                split => walk(split, pick, out),
            }
        }
    }
    let mut out = HashMap::default();
    walk(shape, pick, &mut out);
    out
}

/// `rect` shrunk to nothing along `direction` at its outer edge: the start for the first
/// child of a split, the end for the second.
fn collapsed(rect: Rect, direction: Direction, first: bool) -> Rect {
    let mut shrunk = rect;
    match (direction, first) {
        (Direction::Horizontal, true) => shrunk.max.x = rect.min.x,
        (Direction::Horizontal, false) => shrunk.min.x = rect.max.x,
        (Direction::Vertical, true) => shrunk.max.y = rect.min.y,
        (Direction::Vertical, false) => shrunk.min.y = rect.max.y,
    }
    shrunk
}

/// Lays a pane's panel out at the size it had when a carry of the dock was lifted, until the
/// carry ends, then at the size it has once the panes come to rest, clipped by the pane as it
/// moves: resizing a panel each frame would lay out and present every app and program in it again
/// (projects/be3/guides/apps/runtime.md, Settling).
#[component]
pub(super) fn DockHeldSize(dock: State, children: Child) -> NodeId {
    let within = use_context::<Springing>();
    let held = create_signal(None::<Vec2>);
    let canvas = NodeRef::new();
    // A carried tool bar only opens and closes bands, so the panels beside them resize then.
    let carrying = create_memo(move || dock.carried().is_some());
    create_effect_on(
        move || carrying.get(),
        move |&carrying, _| {
            let size = carrying
                .then(|| canvas.try_get())
                .flatten()
                .and_then(|canvas| measure(canvas).get_untracked())
                .map(|measured| measured.size());
            held.set(size);
        },
    );
    let arrangement = create_memo(move || {
        let held = held.get();
        Some(CanvasArrangement::new(move |size| {
            let grows = within.map_or(Vec2::ZERO, |within| within.grows());
            let size = held.unwrap_or_else(|| match grows == Vec2::ZERO {
                true => size,
                false => Vec2::new((size.x + grows.x).round(), (size.y + grows.y).round()),
            });
            vec![(0, Rect::from_min_size(Pos2::ZERO, size))]
        }))
    });
    let built = view! {
        <Canvas arrangement>
            <CanvasItem arranged=0u64 clip=false>{children}</CanvasItem>
        </Canvas>
    };
    canvas.fill(built);
    built
}

/// The carried tab or pane over one of `surface`'s places, drawn the size of where it
/// would rest and held under the pointer, and once dropped there, gliding into that rest.
/// `canvas` is the surface's own.
#[component]
pub(super) fn DockGhost(
    dock: State,
    surface: SurfaceId,
    canvas: NodeRef,
) -> DynamicSegment<CanvasItem> {
    let board = drag_board();
    let carried = create_memo(move || {
        let dragged = dock.carried()?;
        let place = dock.over.get()?.get()?;
        if place.surface != Some(surface) {
            return None;
        }
        let frame = board
            .frame_of(&dock.carry(dragged))
            .filter(|frame| !frame.floating)?;
        Some((dragged, frame.item, place))
    });
    // Where it was drawn last, for the glide on release; forgotten once the carry ends, so
    // a later drop that drew no ghost glides from nowhere stale.
    create_effect(move || match carried.get() {
        Some((_, item, _)) => dock.ghost_at.set(Some((surface, item))),
        None if dock.carried().is_none()
            && dock
                .ghost_at
                .get()
                .is_some_and(|(drawn, _)| drawn == surface) =>
        {
            dock.ghost_at.set(None)
        }
        None => {}
    });
    // A drop glides from where the ghost was drawn into its rest.
    let glide = create_signal(Moving::default());
    let settle = use_settle();
    let frames = create_animation(
        move |frame| {
            let mut moved = glide.get_untracked();
            let more = moved.step(settle, frame.delta.as_secs_f32());
            glide.set(moved);
            more
        },
        move || {
            if glide.is_alive() {
                glide.set(Moving::default());
            }
            if dock.landing.is_alive()
                && dock.landing.with_untracked(|landing| {
                    landing.is_some_and(|landing| landing.surface == surface)
                })
            {
                dock.landing.set(None);
            }
        },
    );
    create_effect(move || {
        let Some(landing) = dock
            .landing
            .get()
            .filter(|landing| landing.surface == surface)
        else {
            return;
        };
        untrack(|| {
            glide.set(Moving::from(
                landing.from.min - landing.to.min,
                landing.from.max - landing.to.max,
            ));
            frames.stop();
            frames.start();
        });
    });
    let shown = create_memo(move || {
        if let Some((dragged, item, place)) = carried.get() {
            return Some((dragged, item, Some(place)));
        }
        let landing = dock
            .landing
            .get()
            .filter(|landing| landing.surface == surface)?;
        Some((landing.dragged, glide.get().apply(landing.to), None))
    });
    let rect = create_memo(move || {
        let item = shown.with(|shown| shown.as_ref().map(|(_, item, _)| *item));
        item.zip(canvas.try_get())
            .and_then(|(item, canvas)| Some((item, follow_window_rect(canvas)?.min)))
            .map_or(Rect::ZERO, |(item, origin)| {
                item.translate(-origin.to_vec2())
            })
    });
    let dragged =
        create_memo(move || shown.with(|shown| shown.as_ref().map(|(dragged, ..)| *dragged)));
    let says = create_memo(move || {
        shown.with(|shown| {
            let (dragged, _, place) = shown.as_ref()?;
            dock.says(*dragged, place.as_ref()?)
        })
    });
    let x = create_memo(move || rect.get().min.x);
    let y = create_memo(move || rect.get().min.y);
    let width = create_memo(move || rect.get().width());
    let height = create_memo(move || rect.get().height());
    let preview = dock.preview;
    view! {
        <Show value={move || dragged.get()}>|dragged: ReadSignal<DockDragged>| {
            let dragged = dragged.get_untracked();
            view! {
                <CanvasItem x={x} y={y} width={width} height={height} pointer=false>
                    {preview.call(DockPreviewHandle {
                        dragged,
                        title: create_memo(move || dock.dragged_title(dragged)),
                        icons: create_memo(move || dock.dragged_icons(dragged)),
                        opening: true,
                        says,
                    })}
                </CanvasItem>
            }
        }</Show>
    }
}
