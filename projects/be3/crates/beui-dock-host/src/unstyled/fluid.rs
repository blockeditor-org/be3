//! The fluid preview (projects/be3/decisions/beui_drags_are_reachable_places.md): a carried tab or pane chooses
//! among the places the dock's layout offers, each carrying the state after its drop; the
//! dock lays its panes out as that state would and springs between layouts, panels keep the
//! size they were laid out at until the drop commits, and each pane and row of tabs the drop would
//! make is shown where it would be. `DockState` is untouched until then.

use be_lib_motion::SpringMotion;
use beui_components_unstyled::{Settle, use_settle};
use std::rc::Rc;

use be_lib_stable_hash::HashMap;
use beui_components_unstyled::{DragPoint, PartingGap, ReorderPlace, row_places};
use beui_view::drag::{Candidate, DragSpec, Zone, closest, custom};
use beui_view::measure::window_rect;
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::pixel_grid::PixelGrid;
use beui_view::types::window::WindowId;
use beui_view::types::{
    CanvasArrangement, CanvasView, Direction, InertBelow, InsetSides, LayerLevel, Modifiers,
    Placement, Pos2, Rect, Sides, Vec2, pos2,
};

use beui_dock_state::*;

use super::{
    DockBarHandle, DockChromeHandle, DockDragged, DockGripHandle, DockGroupView, DockHalfOpened,
    DockPlateShape, DockPreviewHandle, DockStripHandle, DockTabBody, DockTabHandle, EDGE_ZONE,
    GRAB_OFFSET, OUTER_EDGE, OUTER_EDGE_HELD, Splitters, State, arranged, fitted, ground_of,
    in_window, leaf_key, lines_focus, middle_target, pane_edges, snapped, split_key, strip_menu,
};

/// A place a carried tab or pane can land in the dock: the drop, the state it leaves, the pane that
/// would hold the carried item, and where that rests, in its window's points. The commit replays `drop`
/// on the state as it is at the release.
#[derive(Clone)]
pub(super) struct DockPlace {
    pub(super) drop: DockDrop,
    pub(super) after: Rc<DockState>,
    landed: Option<LeafId>,
    /// The tab of the top row that would hold one more document, and what it would be then.
    grown: Option<(Entry, Entry)>,
    rest: Option<Rect>,
    /// The dock's state it was worked out from (`State::edits`).
    edits: u64,
}

impl PartialEq for DockPlace {
    fn eq(&self, other: &Self) -> bool {
        self.drop == other.drop
            && (Rc::ptr_eq(&self.after, &other.after) || self.after == other.after)
    }
}

impl State {
    /// Follows the place a carry of the dock's own is over, on a page (`over`) or in a bar. The dock
    /// may change under a carry held still, a pane under it close, so the place is worked out anew.
    pub(super) fn follow_place(&self, over: ReadSignal<Option<DockPlace>>) {
        let dock = *self;
        let place = create_memo(move || {
            let dragged = dock.carried.get()?;
            let place = over.get().or_else(|| dock.bar_place.get())?;
            if place.edits == dock.edits.get() {
                return Some(place);
            }
            let state = dock.state.get_untracked();
            untrack(|| dock.carried_out(&state, dragged, place.drop))
        });
        self.place_now.set(Some(place));
        // The memo goes with the tiles, which another mode of the dock has none of.
        on_cleanup(move || {
            let held = dock.place_now;
            if held.is_alive() && held.get_untracked() == Some(place) {
                held.set(None);
            }
        });
    }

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
                origin,
                node,
                gaps: Vec::new(),
                out: &mut candidates,
            };
            // A window of one pane is that pane wherever the pointer is in it, its own bar
            // included, as the pane's own tab bar is the bar's.
            let whole = window.and_then(|window| window.try_get().and_then(window_rect));
            self.zones_in(
                &mut zones,
                Tree::Surface(surface),
                split,
                whole,
                Sides::ZERO,
            );
            let gaps = zones.gaps;
            if candidates.is_empty() {
                continue;
            }
            offering.borrow_mut().push(surface);
            // Before the panes, which a bar at rest is no part of.
            let bars = self.bars_at_rest(&state, dragged, surface, node, origin);
            let held = |candidate| gaps.iter().copied().fold(candidate, Candidate::held_in);
            let candidates = candidates.into_iter().map(held).map(DragSpec::from);
            places.push(
                closest(std::iter::once(bars).chain(candidates))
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
                dock.place(&state, dragged, DockDrop::Window { pos: origin })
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
                let bar = self.bar_rect(leaf)?;
                let row = self.row_of(state, leaf, bar).translate(local);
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
                Some((leaf, row, along, places))
            })
            .collect();
        custom(node, move |local: Pos2, point| {
            let mut bars = bars.iter();
            let over = bars.find(|(_, row, ..)| row.contains_half_open(local));
            let (leaf, _, along, places) = over?;
            let there = dock.bar_rect(*leaf);
            if there.is_some_and(|bar| bar.contains(point.pos)) {
                return None;
            }
            let at = along.main(local.to_vec2());
            let mut over = places.iter();
            let (place, _) = over.find(|(_, (from, to))| (*from..*to).contains(&at))?;
            let state = dock.state.get_untracked();
            let leaf = *leaf;
            let drop = match *place {
                ReorderPlace::Into(onto) => DockDrop::Group { leaf, onto },
                ReorderPlace::After(after) => {
                    let entries = state.entries(leaf);
                    let index = match after {
                        Some(after) => entries.iter().position(|held| *held == after)? + 1,
                        None => 0,
                    };
                    DockDrop::Tab { leaf, index }
                }
            };
            dock.carried_out(&state, dragged, drop)
        })
    }

    /// The places of `tree`'s panes. Where a pane's page has places of its own (the panes of a group
    /// it hosts, or beside its tab's only document), the splits of the pane itself are the thin
    /// outer edge of the page, and all of those lie within it: `taken` is how much of each side of
    /// the tree the panes around it took.
    fn zones_in(
        &self,
        zones: &mut Zones,
        tree: Tree,
        split: bool,
        whole: Option<Rect>,
        taken: Sides,
    ) {
        let Some(area) = self.pane_rect(tree) else {
            return;
        };
        let layout = self.layout_tree(zones.state, tree, area);
        let whole = whole.filter(|_| layout.leaves.len() == 1);
        let local = -zones.origin.to_vec2();
        let splitters = layout.splitters.iter();
        (zones.gaps).extend(splitters.map(|splitter| splitter.handle.translate(local)));
        for (leaf, rect) in layout.leaves {
            let (rect, taken) = match whole {
                Some(whole) => (whole, taken),
                None => (rect, only(taken, lying_along(area, rect))),
            };
            let pages = self.pages_of(zones.state, leaf, rect, taken);
            let first = zones.out.len();
            if split {
                let split = |side| DockDrop::Split { leaf, side };
                self.edges(zones, split, &pages, Sides::ZERO, Depth::Outer);
            }
            let outer = match zones.out.len() > first {
                true => {
                    let page = around(pages.iter().map(|page| page.rect));
                    Sides::symmetric(outer_edge(page.width()), outer_edge(page.height()))
                }
                false => Sides::ZERO,
            };
            let inside = zones.out.len();
            let shown = zones.state.active_entry(leaf);
            let hosted = shown.and_then(Entry::group);
            if let Some(group) = hosted {
                self.zones_in(zones, Tree::Group(group), true, None, taken + outer);
            }
            let beside = zones.out.len();
            if let Some(onto) = shown {
                let drop = |side| DockDrop::Within { leaf, onto, side };
                self.edges(zones, drop, &pages, outer, Depth::Inner);
            }
            let lonely = zones.out.len() == inside;
            if lonely {
                zones.out.truncate(first);
            }
            let pinned = hosted.is_some_and(|group| zones.state.is_pinned(group));
            if split && (lonely || pinned && zones.out.len() == beside) {
                let split = |side| DockDrop::Split { leaf, side };
                self.edges(zones, split, &pages, Sides::ZERO, Depth::Inner);
            }
            // Into a tab of several documents, or its own dock, it goes by the panes there.
            let carried = match zones.dragged {
                DockDragged::Entry(entry) => vec![entry],
                DockDragged::Pane(pane) => zones.state.entries(pane),
                DockDragged::Bar(_) => Vec::new(),
            };
            if shown.is_none_or(|shown| zones.state.joined_by(shown, &carried).is_none()) {
                let pages = pages.iter().map(|page| page.rect.into()).collect();
                self.zone(zones, middle_target(zones.state, leaf), pages, Vec::new());
            }
        }
    }

    /// The places on the four edges of `pages`, as deep as `depth`, but for the `outer` of them.
    fn edges(
        &self,
        zones: &mut Zones,
        drop: impl Fn(Side) -> DockDrop,
        pages: &[Page],
        outer: Sides,
        depth: Depth,
    ) {
        let whole = around(pages.iter().map(|page| page.rect));
        for (at, side) in SIDES.into_iter().enumerate() {
            let length = side.direction().main(whole.size());
            let bands = |reach: f32| {
                let along = pages.iter().filter(|page| page.along[at]);
                along
                    .map(|page| {
                        let left = (-only(outer, page.along)).around(page.rect);
                        let band = band(page.rect, side, reach).intersect(left);
                        Zone::from(band).nearest_edge(side, page.among(whole))
                    })
                    .collect()
            };
            let reach = match depth {
                Depth::Outer => outer_edge(length),
                Depth::Inner => length * EDGE_ZONE,
            };
            let held = match depth {
                Depth::Outer => {
                    let next = (reach + length * EDGE_ZONE) / 2.0;
                    bands(OUTER_EDGE_HELD.min(next))
                }
                Depth::Inner => Vec::new(),
            };
            self.zone(zones, drop(side), bands(reach), held);
        }
    }

    /// What a pane shows under its row of tabs, or each pane it holds under its own, with the splitter
    /// after it, but for what is `taken` of its sides.
    fn pages_of(&self, state: &DockState, leaf: LeafId, rect: Rect, taken: Sides) -> Vec<Page> {
        let hosted = state.active_entry(leaf).and_then(Entry::group);
        let inner = hosted.and_then(|group| {
            let tree = Tree::Group(group);
            let area = self.pane_rect(tree)?;
            Some((area, self.layout_tree(state, tree, area)))
        });
        let Some((area, layout)) = inner else {
            let body = self.body_of(state, leaf, rect);
            return vec![Page {
                rect: (-taken).around(body),
                along: [true; 4],
            }];
        };
        let within = layout.leaves.into_iter().flat_map(|(leaf, rect)| {
            let along = lying_along(area, rect);
            let mut pages = self.pages_of(state, leaf, rect, only(taken, along));
            // Short of the row that begins where the splitter ends.
            let over = self.thickness - 1.0;
            let splitter = Sides::new(0.0, 0.0, over, over);
            for page in &mut pages {
                let inner = [0, 1, 2, 3].map(|side| page.along[side] && !along[side]);
                page.rect = only(splitter, inner).around(page.rect);
                for (held, along) in page.along.iter_mut().zip(along) {
                    *held &= along;
                }
            }
            pages
        });
        within.collect()
    }

    /// `leaf`'s row of tabs, whose tabs are in `bar`, with what is before and after them.
    fn row_of(&self, state: &DockState, leaf: LeafId, bar: Rect) -> Rect {
        let Some(mut row) = self.rect_after(state, leaf, 0) else {
            return bar;
        };
        let body = self.body_of(state, leaf, row);
        match state.is_vertical(leaf) {
            true => row.max.x = body.left(),
            false => row.max.y = body.top(),
        }
        row.union(bar)
    }

    /// A pane without its tab bar, which is the bar's to part for a carried tab.
    fn body_of(&self, state: &DockState, leaf: LeafId, rect: Rect) -> Rect {
        let Some(bar) = self.bar_rect(leaf) else {
            return rect;
        };
        let mut body = rect;
        match state.is_vertical(leaf) {
            true if bar.right() > body.left() && bar.right() < body.right() => {
                body.min.x = (bar.right() + self.thickness).min(body.max.x);
            }
            true => {}
            false => body.min.y = body.min.y.max(bar.bottom()).min(body.max.y),
        }
        body
    }

    /// A place chosen in `zone`, and then kept in `held`, if that is another.
    fn zone(&self, zones: &mut Zones, drop: DockDrop, mut zone: Vec<Zone>, held: Vec<Zone>) {
        zone.retain(|zone| zone.within.width() > 0.0 && zone.within.height() > 0.0);
        if zone.is_empty() {
            return;
        }
        let Some(place) = self.place(zones.state, zones.dragged, drop) else {
            return;
        };
        let rest = place
            .rest
            .unwrap_or_else(|| around(zone.iter().map(|zone| zone.within)));
        let label = self.place_label(zones.state, &place);
        let local = -zones.origin.to_vec2();
        let there = |zone: Zone| Zone {
            within: zone.within.translate(local),
            nearest: (zone.nearest).map(|(side, of)| (side, of.translate(local))),
        };
        let candidate = Candidate::new(place, rest.translate(local), zones.node).labelled(label);
        let candidate = zone
            .into_iter()
            .map(there)
            .fold(candidate, Candidate::zoned);
        let held = held.into_iter().map(there);
        zones.out.push(held.fold(candidate, Candidate::held_in));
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
                match state.tree_of(leaf) {
                    Some(Tree::Group(group)) if state.is_pinned(group) => beside,
                    Some(Tree::Group(_)) => format!("in this tab, {beside}"),
                    _ => format!("beside all tabs, {beside}"),
                }
            }
            DockDrop::Within { leaf, side, .. } => {
                format!("in this tab, {} {}", sides(side), named(leaf))
            }
            DockDrop::Group { leaf, .. } => format!("with {}", named(leaf)),
            DockDrop::Tab { leaf, .. } => format!("in {}", named(leaf)),
            DockDrop::Half { side } => sides(side).to_owned(),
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
    ) -> Option<DockPlace> {
        let place = self.carried_out(state, dragged, drop)?;
        (*place.after != *state).then_some(place)
    }

    /// The place `drop` is for `dragged`, if the state still has both and admits it there.
    fn carried_out(
        &self,
        state: &DockState,
        dragged: DockDragged,
        drop: DockDrop,
    ) -> Option<DockPlace> {
        if drop
            .leaf()
            .is_some_and(|leaf| state.tree_of(leaf).is_none())
        {
            return None;
        }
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
        drop_in(&mut after, dragged, drop);
        let landed = shown_in(state, dragged)
            .and_then(|moved| landed(state, &after, moved))
            .map(|(leaf, _)| leaf);
        let rest = landed.and_then(|leaf| self.rect_after(&after, leaf, 0));
        Some(DockPlace {
            drop,
            grown: landed.and_then(|leaf| grown(state, &after, drop, leaf)),
            landed,
            after: Rc::new(after),
            rest,
            edits: self.edits.get_untracked(),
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
        let Some(now) = self.rect_after(&state, leaf, 0) else {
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

    /// The place a carry of the dock's own is over, on a page or in a bar; tracked.
    fn place_over(&self) -> Option<DockPlace> {
        self.place_now.get()?.get()
    }

    /// The state after the drop on the place a carry of the dock's own is over, and the pane that
    /// holds what is carried then; tracked.
    pub(super) fn place_landing(&self) -> Option<(Rc<DockState>, LeafId)> {
        let place = self.place_over()?;
        Some((place.after, place.landed?))
    }

    /// What `leaf`, a pane of the state after a drop, shows of what is carried. Another place, over
    /// before this pane is gone, may name another pane so.
    pub(super) fn lands_in(self, leaf: LeafId) -> Memo<Option<Entry>> {
        create_memo(move |last: Option<&Option<Entry>>| {
            let place = self.place_over();
            match place.filter(|place| place.landed == Some(leaf)) {
                Some(place) => self.lands(&place),
                None => last.copied().flatten(),
            }
        })
    }

    /// The state the dock is drawn as while a carry of its own is over a place: the state
    /// after the drop there; tracked.
    pub(super) fn previewed(&self) -> Option<Rc<DockState>> {
        self.place_over().map(|place| place.after)
    }

    /// Reads the state the dock is drawn as, carrying or not; tracked.
    pub(super) fn drawn<T>(&self, read: impl FnOnce(&DockState) -> T) -> T {
        match self.previewed() {
            Some(after) => read(&after),
            None => self.state.with(read),
        }
    }

    /// Whether what is carried is the page `leaf` shows; tracked.
    pub(super) fn carries_page_of(&self, leaf: LeafId) -> bool {
        let carried = self.carried_entry();
        carried.is_some() && carried == self.state.with(|state| state.active_entry(leaf))
    }

    /// What is carried, by what would show it: a tab, or a pane by the tab it shows; tracked.
    pub(super) fn carried_entry(&self) -> Option<Entry> {
        let dragged = self.carried.get()?;
        self.state.with(|state| shown_in(state, dragged))
    }

    /// What `place` shows of what is carried in the pane that is to hold it, as the state has it now: all
    /// of it, or a document of a tab of several that joins another there; tracked.
    fn lands(&self, place: &DockPlace) -> Option<Entry> {
        let carried = self.carried_entry()?;
        let shown = place.after.active_entry(place.landed?)?;
        let shown = place.after.joined_entry(shown);
        self.state.with(|state| {
            let held = std::iter::once(carried).chain(state.documents(carried));
            held.into_iter()
                .find(|entry| state.joined_entry(*entry) == shown)
        })
    }

    /// What `leaf` shows in place of its own page while a carry of the dock's own is over a place, if
    /// anything: where it showed what is carried, what the drop leaves it, or nothing as it closes,
    /// and where its bar takes that, the page of it; tracked.
    pub(super) fn left_after(&self, leaf: LeafId) -> Option<Option<Entry>> {
        let place = self.place_over()?;
        // Shown nowhere else, it stays where it is.
        let lands = self.lands(&place)?;
        let after = &place.after;
        let there = place.landed == Some(leaf);
        if !self.carries_page_of(leaf) {
            // Any other pane keeps its page, also in another tab or as the tab it is alone in then. The
            // rest is shown over it, in an opening of its own (`joined`).
            let empty = self.state.with(|state| state.entries(leaf).is_empty());
            let takes = there && !empty && matches!(place.drop, DockDrop::Tab { .. });
            return takes.then_some(Some(lands));
        }
        self.state.with(|state| {
            let moves = matches!(place.drop, DockDrop::Window { .. })
                || after.tree_of(leaf) != state.tree_of(leaf);
            if there {
                return moves.then_some(None);
            }
            // A pane its tab no longer needs is gone, and what it is left with shows in that tab.
            let shows = |entry: &Entry| {
                let held = after.locate(*entry).map(|(leaf, _)| leaf);
                held.and_then(|leaf| after.active_entry(leaf)) == Some(*entry)
            };
            let own = state.entries(leaf).into_iter();
            Some(
                own.filter(|entry| Some(*entry) != state.active_entry(leaf))
                    .find(shows),
            )
        })
    }

    /// The window that a drop where the carry is would make, or would move there as all that is in it
    /// is carried, the pane in it, and where it would be in the dock; tracked.
    fn window_after(&self) -> Option<(SurfaceId, LeafId, Rect)> {
        let place = self.place_over()?;
        let landed = place.landed?;
        if !matches!(place.drop, DockDrop::Window { .. }) {
            return None;
        }
        let surface = place.after.surface_of(landed)?;
        let rect = place.after.window_rect(surface)?;
        let ground = ground_of(rect, &self.grounds());
        let size = fitted(rect.size(), ground.size());
        Some((surface, landed, Rect::from_min_size(rect.min, size)))
    }

    /// Whether `window` would be elsewhere, or no more, were what is carried dropped where it is;
    /// tracked.
    pub(super) fn window_leaves(&self, window: SurfaceId) -> bool {
        let moved = self.window_after().map(|(moved, ..)| moved);
        moved == Some(window)
            || self
                .previewed()
                .is_some_and(|after| after.window_rect(window).is_none())
    }

    /// The panes of `tree` in the state `after` a drop. A tab of two documents that one is carried out
    /// of becomes the other, whose pane then has all the room; tracked.
    pub(super) fn shape_after(&self, after: &DockState, tree: Tree) -> Option<DockShape> {
        let shape = self.shape(after, tree);
        let dragged = self.carried.get()?;
        shape.or_else(|| {
            let Tree::Group(group) = tree else {
                return None;
            };
            self.state.with(|state| {
                let (holder, _) = state.holder(group)?;
                let stays = |entry: &Entry| {
                    let held = after.locate(*entry).map(|(leaf, _)| leaf);
                    dragged != DockDragged::Entry(*entry) && held == Some(holder)
                };
                let leaves = state.tree_leaves(tree).into_iter();
                leaves
                    .filter(|leaf| dragged != DockDragged::Pane(*leaf))
                    .find(|leaf| state.entries(*leaf).iter().any(stays))
                    .map(DockShape::Leaf)
            })
        })
    }

    /// Where the panes of the tab that `leaf` is in after a drop would be on its page.
    fn arranged_after(self, leaf: LeafId) -> Memo<Option<CanvasArrangement>> {
        let after = self.previewed_last();
        let scale = pixels_per_point();
        create_memo(move || {
            let after = after.get()?;
            let shape = self.shape(&after, after.tree_of(leaf)?)?;
            let splitters = Splitters {
                thickness: self.thickness,
                reach: self.reach,
                grid: PixelGrid::new(scale.get()),
            };
            Some(CanvasArrangement::new(move |size| {
                arranged(&shape, Rect::from_min_size(Pos2::ZERO, size), splitters)
            }))
        })
    }

    /// The state last drawn in a part made for a drop: dropped, there is no such state any more, and
    /// the part goes with it.
    pub(super) fn previewed_last(self) -> Memo<Option<Rc<DockState>>> {
        create_memo(move |last: Option<&Option<Rc<DockState>>>| {
            self.previewed().or_else(|| last.cloned().flatten())
        })
    }

    /// What `entry`, a tab, would be after the drop a carry of the dock's own is over, where it would
    /// hold more documents or fewer; tracked.
    pub(super) fn becomes(&self, entry: Entry) -> Option<(Rc<DockState>, Entry)> {
        let place = self.place_over()?;
        if let Some((_, grown)) = place.grown.filter(|(tab, _)| *tab == entry) {
            return Some((place.after, grown));
        }
        entry.group()?;
        let after = &place.after;
        let then = match after.locate(entry) {
            Some(_) => entry,
            // Left with one, it is that.
            None => {
                let carried = self.carried_entry();
                self.state.with(|state| {
                    let (holder, _) = state.locate(entry)?;
                    let there =
                        |held: &Entry| after.locate(*held).is_some_and(|(at, _)| at == holder);
                    let mut documents = state.documents(entry).into_iter();
                    documents.find(|held| Some(*held) != carried && there(held))
                })?
            }
        };
        Some((place.after, then))
    }

    /// The pane that would show what is carried in the place of `leaf`, or of its page, for a carry
    /// over the middle of it, or of its tab; tracked.
    fn joined(&self, leaf: LeafId) -> Option<LeafId> {
        let place = self.place_over()?;
        let vacant = || self.state.with(|state| state.entries(leaf).is_empty());
        let at = match place.drop {
            DockDrop::Group { leaf: at, .. } => at == leaf,
            DockDrop::Tab { leaf: at, .. } => at == leaf && vacant(),
            _ => false,
        };
        place.landed.filter(|_| at)
    }

    /// The pane that would hold the only document of `leaf`'s tab, for a carry over a place beside
    /// it; tracked.
    pub(super) fn kept_within(&self, leaf: LeafId) -> Option<LeafId> {
        let place = self.place_over()?;
        let within = matches!(place.drop, DockDrop::Within { leaf: at, .. } if at == leaf);
        let group = place.after.active_entry(leaf).filter(|_| within)?.group()?;
        let leaves = place.after.tree_leaves(Tree::Group(group)).into_iter();
        leaves.filter(|leaf| Some(*leaf) != place.landed).last()
    }

    /// How `leaf`'s page parts for a carried tab or pane over a place beside the only document its
    /// tab holds; tracked.
    pub(super) fn parted_within(&self, leaf: LeafId) -> Option<DockShape> {
        let place = self.place_over()?;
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
        self.place(&state, dragged, DockDrop::Group { leaf, onto })
    }

    /// Parts the dock too while `leaf`'s tab bar parts for a carried tab or pane from
    /// elsewhere, or takes one into a tab, as dropping it there would leave the dock (its old pane
    /// closing).
    pub(super) fn part_for_bar(
        &self,
        leaf: LeafId,
        gap: Memo<Option<PartingGap<Entry>>>,
        visited: Memo<bool>,
        into: Memo<Option<Entry>>,
    ) {
        let dock = *self;
        // The gap closing where a tab was carried from is no place.
        let before = create_memo(move || {
            let visited = visited.get();
            gap.with(|gap| gap.as_ref().filter(|_| visited).map(|gap| gap.before))
        });
        create_effect(move || {
            let into = into.get().and_then(|onto| {
                let dragged = dock.carried.get()?;
                untrack(|| dock.place_into(leaf, dragged, onto))
            });
            let place = into.or_else(|| {
                let before = before.get()?;
                let dragged = dock.carried.get()?;
                untrack(|| {
                    let state = dock.state.get_untracked();
                    let entries = state.entries(leaf);
                    let index = before
                        .and_then(|before| entries.iter().position(|entry| *entry == before))
                        .unwrap_or(entries.len());
                    dock.place(&state, dragged, DockDrop::Tab { leaf, index })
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

    /// Drops `dragged` on `place`, or nowhere, if the state no longer has that.
    pub(super) fn commit_drop(&self, dragged: DockDragged, place: DockPlace) {
        let state = self.state.get_untracked();
        if self.carried_out(&state, dragged, place.drop).is_some() {
            self.drop_carried(dragged, place.drop);
        }
    }

    /// Drops `dragged` on `drop`, and gives the tab that shows then the keyboard: the focus on its row
    /// goes on to its page as that is shown, but for a row that stays, in its own bar.
    pub(super) fn drop_carried(&self, dragged: DockDragged, drop: DockDrop) {
        let before = self.state.get_untracked();
        let shown = shown_in(&before, dragged);
        let on_row = match dragged {
            DockDragged::Entry(entry) => self.focus_moving_with(entry),
            _ => None,
        };
        let from = shown.and_then(|entry| before.locate(entry));
        let own = matches!(drop, DockDrop::Tab { .. }) && drop.leaf() == from.map(|(leaf, _)| leaf);
        self.edit(|state| {
            drop_in(state, dragged, drop);
            self.keyboard_follows_move(state, on_row.filter(|_| !own));
        });
        if on_row.is_some() {
            return;
        }
        let tab = self.state.with_untracked(|state| {
            let (leaf, entry) = landed(&before, state, shown?)?;
            (state.active_entry(leaf) == Some(entry)).then(|| state.shown_tab(entry))?
        });
        if let Some(tab) = tab {
            self.give_keyboard(tab);
        }
    }

    /// How large `tab`'s panel stays while a carry of the dock's own lasts, wherever that shows it: as it
    /// is, or, hidden, as the page over it in its pane. None where one of the two is several panes,
    /// which part it another way.
    fn size_held(&self, tab: TabId) -> Option<Vec2> {
        let over = self.state.with_untracked(|state| {
            let mut entry = Entry::Tab(tab);
            loop {
                let (leaf, _) = state.locate(entry)?;
                let shown = state.active_entry(leaf)?;
                if shown != entry {
                    return Some((entry, shown));
                }
                match state.tree_of(leaf)? {
                    Tree::Group(group) => entry = Entry::Group(group),
                    Tree::Surface(_) => return Some((Entry::Tab(tab), Entry::Tab(tab))),
                }
            }
        });
        let (own, over) = over?;
        let [_] = untrack(|| self.entry_shows(own))[..] else {
            return None;
        };
        let [over] = untrack(|| self.entry_shows(over))[..] else {
            return None;
        };
        self.panel_sizes
            .with(|sizes| sizes.borrow().get(&over).copied())
    }
}

fn drop_in(state: &mut DockState, dragged: DockDragged, drop: DockDrop) {
    match dragged {
        DockDragged::Entry(entry) => state.drop_entry(entry, drop),
        DockDragged::Pane(leaf) => state.drop_leaf(leaf, drop),
        DockDragged::Bar(_) => {}
    }
}

/// `dragged` by what would show it: a tab, or a pane by the tab it shows.
fn shown_in(state: &DockState, dragged: DockDragged) -> Option<Entry> {
    match dragged {
        DockDragged::Entry(entry) => Some(entry),
        DockDragged::Pane(leaf) => state.active_entry(leaf),
        DockDragged::Bar(_) => None,
    }
}

/// Where `moved` of the state `before` a drop is `after` it, and what stands for it there. A tab of
/// several documents that joins another is no more: the first of them the pane shows does.
fn landed(before: &DockState, after: &DockState, moved: Entry) -> Option<(LeafId, Entry)> {
    let held = |entry: Entry| Some((after.locate(entry)?.0, entry));
    held(moved).or_else(|| {
        let documents = before.documents(moved).into_iter().filter_map(held);
        let documents: Vec<_> = documents.collect();
        let shown = |(leaf, entry): &&(LeafId, Entry)| after.active_entry(*leaf) == Some(*entry);
        let shown = documents.iter().find(shown);
        shown.or_else(|| documents.first()).copied()
    })
}

/// The tab of the top row the drop makes for `leaf` with one that is there now: as it is in `state` and
/// after the drop.
fn grown(
    state: &DockState,
    after: &DockState,
    drop: DockDrop,
    leaf: LeafId,
) -> Option<(Entry, Entry)> {
    let group = after.document_group_of(leaf)?;
    let to = Entry::Group(group);
    let (DockDrop::Group { onto, .. } | DockDrop::Within { onto, .. }) = drop else {
        return None;
    };
    state.locate(to).is_none().then_some((onto, to))
}

const SIDES: [Side; 4] = [Side::Left, Side::Right, Side::Above, Side::Below];

/// What gathering a surface's places carries along.
struct Zones<'a> {
    state: &'a DockState,
    dragged: DockDragged,
    origin: Pos2,
    node: NodeRef,
    /// The splitters between the panes, which choose no place and keep the one chosen last.
    gaps: Vec<Rect>,
    out: &'a mut Vec<Candidate<DockPlace>>,
}

/// Part of what a pane shows: the page of one pane it holds, or its own.
struct Page {
    rect: Rect,
    /// Which of its sides, as `SIDES` lists them, lie along the pane's.
    along: [bool; 4],
}

impl Page {
    /// What its edges are measured in, so that the nearest is one it has: the `whole` its pane shows,
    /// but no further than its own rect on the sides it lies along.
    fn among(&self, whole: Rect) -> Rect {
        let side = |at: usize| match self.along[at] {
            true => edge_of(self.rect, SIDES[at]),
            false => edge_of(whole, SIDES[at]),
        };
        Rect::from_min_max(pos2(side(0), side(2)), pos2(side(1), side(3)))
    }
}

/// `sides`, but nothing on those `along` leaves out.
fn only(sides: Sides, along: [bool; 4]) -> Sides {
    let [left, right, top, bottom] = along.map(|along| if along { 1.0 } else { 0.0 });
    Sides::new(
        sides.left * left,
        sides.top * top,
        sides.right * right,
        sides.bottom * bottom,
    )
}

/// Which sides of `rect`, as `SIDES` lists them, lie along those of `area`.
fn lying_along(area: Rect, rect: Rect) -> [bool; 4] {
    SIDES.map(|side| (edge_of(rect, side) - edge_of(area, side)).abs() < 1.0)
}

fn around(rects: impl IntoIterator<Item = Rect>) -> Rect {
    (rects.into_iter())
        .reduce(|all, rect| all.union(rect))
        .unwrap_or(Rect::ZERO)
}

fn edge_of(rect: Rect, side: Side) -> f32 {
    match side {
        Side::Left => rect.left(),
        Side::Right => rect.right(),
        Side::Above => rect.top(),
        Side::Below => rect.bottom(),
    }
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
    thickness: f32,
    reach: f32,
    /// What the window covers of the area.
    covers: ReadSignal<Sides>,
    /// How much larger each item comes to rest than the last layout drew it, for the growth of
    /// the pane around them that it was asked under.
    grows: Grows,
    /// The pane its tree is in, of a tree around it.
    within: Stored<Option<Springing>>,
    scale: Memo<f32>,
    frames: Animation,
}

type Grows = Stored<std::cell::RefCell<Option<(Vec2, HashMap<u64, Vec2>)>>>;

/// The pane a part of the dock is built in, by which the part knows how far that is from its size
/// at rest.
#[derive(Clone, Copy)]
pub(super) struct Springing(Option<(Parting, LeafId)>);

impl Springing {
    pub(super) fn new(parting: Parting, leaf: LeafId) -> Self {
        Self(Some((parting, leaf)))
    }

    /// Of a part laid out as it comes to rest, whatever the panes around it do.
    fn at_rest() -> Self {
        Self(None)
    }

    /// Whether the pane, or one around it, is on its way; tracked.
    pub(super) fn moves(&self) -> bool {
        let Some((Parting { moving, within, .. }, _)) = self.0 else {
            return false;
        };
        moving.with(|moving| !moving.is_empty())
            || within.with(|within| within.is_some_and(|within| within.moves()))
    }

    /// How much larger the pane comes to rest than the layout under way draws it, which laid the
    /// pane out before what is in it.
    pub(super) fn grows(&self) -> Vec2 {
        self.0
            .map_or(Vec2::ZERO, |(parting, leaf)| parting.grows(leaf_key(leaf)))
    }
}

impl Parting {
    fn new(
        shape: Memo<Option<DockShape>>,
        target: Memo<Option<DockShape>>,
        (thickness, reach): (f32, f32),
        covers: ReadSignal<Sides>,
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
            thickness,
            reach,
            covers,
            grows: store(std::cell::RefCell::default()),
            within: store(use_context()),
            scale: pixels_per_point(),
            frames,
        }
    }

    /// Where each pane and splitter lies in `area` (`targets`), those along an edge that is covered
    /// reaching on beneath it.
    fn targets(
        &self,
        shape: &DockShape,
        target: Option<&DockShape>,
        area: Rect,
    ) -> Vec<(u64, Rect)> {
        let covers = self.covers.get_untracked();
        let inner = (-covers).around(area);
        let mut laid = targets(shape, target, inner, self.splitters());
        if covers == Sides::ZERO {
            return laid;
        }
        // One shrunk away into an edge goes beneath it whole.
        let reach = |(min, max): (f32, f32), inner: (f32, f32), outer: (f32, f32)| {
            let first = min - inner.0 < 0.5;
            let last = inner.1 - max < 0.5;
            match (first, last) {
                (true, false) if max - min < 0.5 => (outer.0, outer.0),
                (false, true) if max - min < 0.5 => (outer.1, outer.1),
                _ => (
                    if first { outer.0 } else { min },
                    if last { outer.1 } else { max },
                ),
            }
        };
        for (_, rect) in &mut laid {
            let x = (rect.min.x, rect.max.x);
            let y = (rect.min.y, rect.max.y);
            let x = reach(x, (inner.min.x, inner.max.x), (area.min.x, area.max.x));
            let y = reach(y, (inner.min.y, inner.max.y), (area.min.y, area.max.y));
            *rect = Rect::from_min_max(pos2(x.0, y.0), pos2(x.1, y.1));
        }
        laid
    }

    fn splitters(&self) -> Splitters {
        Splitters {
            thickness: self.thickness,
            reach: self.reach,
            grid: PixelGrid::new(self.scale.get_untracked()),
        }
    }

    /// The springs now; tracked, so the arrangement over them follows each frame.
    fn moving(&self) -> Rc<HashMap<u64, Moving>> {
        self.moving.get()
    }

    /// The layout changed to `target` (or back to `shape`'s): each item springs from where
    /// it was drawn. A pane that only exists after the drop grows out of its edge, that of the
    /// place it is over now while nothing of it was seen at another.
    fn part(&self, shape: Option<&DockShape>, target: Option<&DockShape>) {
        let Some(shape) = shape else {
            return;
        };
        let (area, drawn) = self.drawn.with(|drawn| drawn.borrow().clone());
        if area.width() <= 0.0 && area.height() <= 0.0 {
            return;
        }
        let laid = self.targets(shape, target, area);
        let here = shape.leaves();
        let grown = target.map(|target| edges(target, &|leaf| !here.contains(&leaf)));
        let mut next = HashMap::<u64, Moving>::default();
        for (key, rect) in laid {
            let edge = grown.as_ref().and_then(|grown| grown.get(&key));
            let edge = edge.map(|(direction, first)| collapsed(rect, *direction, *first, SHUT));
            let seen = drawn
                .get(&key)
                .copied()
                .filter(|drawn| edge.is_none() || drawn.width() > SHUT && drawn.height() > SHUT);
            let Some(from) = seen.or(edge) else {
                continue;
            };
            let speed = seen.and_then(|_| {
                self.moving
                    .with_untracked(|moving| moving.get(&key).copied())
            });
            let speed = speed.unwrap_or_default();
            let (min, max) = (from.min - rect.min, from.max - rect.max);
            // An item already where the new layout puts it stays there; one still away
            // keeps the speed it had, so a change of place mid-flight bends its path, and
            // may pass its new place once.
            if min == Vec2::ZERO && max == Vec2::ZERO {
                continue;
            }
            next.insert(key, speed.retarget(min, max));
        }
        self.grows.with(|held| *held.borrow_mut() = None);
        self.moving.set(Rc::new(next));
        self.frames.start();
    }

    /// Every item is where the layout puts it.
    fn rest(&self) {
        self.frames.stop();
        self.moving.set(Rc::default());
    }

    /// The page drawn as the pane `was` is that of `now` from here on.
    fn goes_on_as(&self, was: LeafId, now: LeafId) {
        let (was, now) = (leaf_key(was), leaf_key(now));
        self.drawn.with(|drawn| {
            let (_, drawn) = &mut *drawn.borrow_mut();
            if let Some(rect) = drawn.remove(&was) {
                drawn.insert(now, rect);
            }
        });
        let mut moving = HashMap::clone(&self.moving.get_untracked());
        if let Some(moved) = moving.remove(&was) {
            moving.insert(now, moved);
            self.moving.set(Rc::new(moving));
        }
    }

    /// Goes on from where a page around it was drawn parted, for the panes of `shape`, which the
    /// drop has now made in it.
    fn go_on(&self, shape: Option<&DockShape>) {
        let around = self.within.with(|within| *within);
        let (Some(shape), Some(Springing(Some((parting, leaf))))) = (shape, around) else {
            return;
        };
        let (area, mut drawn) = parting.drawn.with(|drawn| drawn.borrow().clone());
        let leaves = shape.leaves();
        let made = |leaf: &&LeafId| !drawn.contains_key(&leaf_key(**leaf));
        let kept: Vec<LeafId> = leaves.iter().filter(made).copied().collect();
        let page = drawn.get(&leaf_key(leaf)).copied();
        if let ([kept], Some(page)) = (&*kept, page)
            && leaves.len() > 1
        {
            drawn.insert(leaf_key(*kept), page);
            self.drawn.with(|held| *held.borrow_mut() = (area, drawn));
            self.part(Some(shape), None);
        }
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
        let drawn: Vec<(u64, Rect)> = self
            .targets(shape, target, area)
            .into_iter()
            .map(|(key, rect)| match moving.get(&key) {
                // Past its place a spring still stays in the dock.
                Some(moved) => (
                    key,
                    snapped(moved.apply(rect).intersect(area), self.splitters().grid),
                ),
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
            self.targets(&shape, target.as_ref(), area)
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
    let covers = create_signal(Sides::ZERO);
    parted_beneath(dock, shape, target, covers.read_only())
}

/// `parted`, where the window `covers` some of the canvas: the panes share the rest of it, and reach
/// on beneath that.
pub(super) fn parted_beneath(
    dock: State,
    shape: Memo<Option<DockShape>>,
    target: Memo<Option<DockShape>>,
    covers: ReadSignal<Sides>,
) -> (Parting, Memo<Option<CanvasArrangement>>) {
    let parting = Parting::new(shape, target, (dock.thickness, dock.reach), covers);
    let moves = dock.counts_moving();
    create_effect_on_change(
        move || (shape.get(), target.get()),
        move |(shape, target), (before, was)| {
            let stays = before.as_ref().zip(shape.as_ref());
            let stays = stays.and_then(|(before, shape)| {
                let (from, to) = dock.stays_through(before, shape)?;
                let mut before = before.clone();
                super::halves::put_for(&mut before, from, to);
                parting.goes_on_as(from, to);
                Some(before)
            });
            if let Some(before) = stays {
                parting.part(Some(&before), target.as_ref().or(shape.as_ref()));
                return;
            }
            // Dropped in a tab, the panes are those of the tree now in it, which goes on from here.
            let made = |leaf: &LeafId| {
                let here = shape
                    .as_ref()
                    .is_some_and(|shape| shape.leaves().contains(leaf));
                let state = dock.state;
                !here && state.with_untracked(|state| state.tree_of(*leaf).is_some())
            };
            let was_made = was
                .as_ref()
                .is_some_and(|was| was.leaves().iter().any(made));
            if target.is_none() && was_made {
                parting.rest();
            } else if target.is_some() || was.is_some() {
                parting.part(shape.as_ref(), target.as_ref());
            }
        },
    );
    untrack(|| shape.with(|shape| parting.go_on(shape.as_ref())));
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
        parting.covers.with(|_| ());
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
/// splitter that would go goes with it, and a pane only `target` has is laid out too
/// (`DockOpenings`). One pass over each shape.
fn targets(
    shape: &DockShape,
    target: Option<&DockShape>,
    area: Rect,
    splitters: Splitters,
) -> Vec<(u64, Rect)> {
    let Some(target) = target else {
        return arranged(shape, area, splitters);
    };
    let mut out = arranged(target, area, splitters);
    let shown: HashMap<u64, ()> = out.iter().map(|(key, _)| (*key, ())).collect();
    let here = shape.layout(area, splitters.thickness);
    let gone = edges(shape, &|leaf| !shown.contains_key(&leaf_key(leaf)));
    for (leaf, rect) in here.leaves {
        let key = leaf_key(leaf);
        if shown.contains_key(&key) {
            continue;
        }
        let shrunk = match gone.get(&key) {
            Some((direction, first)) => {
                collapsed(snapped(rect, splitters.grid), *direction, *first, 0.0)
            }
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

/// How long a pane is as it starts to open. Of no length, it would show nothing of a page carried
/// there, whose app would be hidden for a frame.
const SHUT: f32 = 1.0;

/// `rect` shrunk to `length` along `direction` at its outer edge: the start for the first
/// child of a split, the end for the second.
fn collapsed(rect: Rect, direction: Direction, first: bool, length: f32) -> Rect {
    let mut shrunk = rect;
    match (direction, first) {
        (Direction::Horizontal, true) => shrunk.max.x = rect.min.x + length,
        (Direction::Horizontal, false) => shrunk.min.x = rect.max.x - length,
        (Direction::Vertical, true) => shrunk.max.y = rect.min.y + length,
        (Direction::Vertical, false) => shrunk.min.y = rect.max.y - length,
    }
    shrunk
}

/// Lays a pane's panel out at one size while a carry of the dock lasts (`State::size_held`), then, and
/// where it has none, at the size it has once the panes come to rest, clipped by the pane as it
/// moves: resizing a panel each frame would lay out and present every app and program in it again
/// (projects/be3/guides/apps/runtime.md, Settling).
#[component]
pub(super) fn DockHeldSize(
    dock: State,
    /// The tab whose panel it is. What is none's is laid out for each place.
    tab: Prop<Option<TabId>>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let within = use_context::<Springing>();
    // What is in it is laid out as it comes to rest, whatever the panes around it do.
    provide_context(Springing::at_rest());
    let content = content.call();
    let tab = tab.memo();
    // A carried tool bar only opens and closes bands, so the panels beside them resize then.
    let carrying = create_memo(move || dock.carried.get().is_some());
    let arrangement = create_memo(move || {
        let (tab, carrying) = (tab.get(), carrying.get());
        let held = tab.filter(|_| carrying).and_then(|tab| dock.size_held(tab));
        Some(CanvasArrangement::new(move |size| {
            let grows = within.map_or(Vec2::ZERO, |within| within.grows());
            let size = held.unwrap_or_else(|| match grows == Vec2::ZERO {
                true => size,
                false => Vec2::new((size.x + grows.x).round(), (size.y + grows.y).round()),
            });
            if let Some(tab) = tab.filter(|_| !carrying) {
                dock.panel_sizes
                    .with(|sizes| sizes.borrow_mut().insert(tab, size));
            }
            vec![(0, Rect::from_min_size(Pos2::ZERO, size))]
        }))
    });
    // The pane then shows what it has room for of the panel, as a view onto it.
    let parted = create_memo(move || carrying.get() || within.is_some_and(|within| within.moves()));
    let view = create_memo(move || parted.get().then(|| CanvasView::new(Pos2::ZERO, 1.0)));
    // A canvas passes on no insets, so it reaches over them and offers them to the panel itself.
    let covers = create_signal(Sides::ZERO);
    view! {
        <Frame takes_insets={InsetSides::ALL} on_insets={covers}>
            <Canvas arrangement view>
                <CanvasItem arranged=0u64 clip={parted}>
                    <Frame padding={covers}>{content}</Frame>
                </CanvasItem>
            </Canvas>
        </Frame>
    }
}

/// The panes a drop on the place a carry is over would make in a tree laid out as `shape`, which
/// parts to `target` for them.
#[component]
pub(super) fn DockOpenings(
    dock: State,
    shape: Memo<Option<DockShape>>,
    target: Memo<Option<DockShape>>,
    parting: Parting,
) -> DynamicSegment<CanvasItem> {
    let opened = create_memo(move || {
        let here = shape.with(|shape| shape.as_ref().map(DockShape::leaves).unwrap_or_default());
        let mut leaves = target.with(|to| to.as_ref().map(DockShape::leaves).unwrap_or_default());
        leaves.retain(|leaf| !here.contains(leaf));
        leaves
    });
    view! {
        <ForEach value={opened}>|leaf: LeafId| {
            let dock = dock;
            provide_context(Springing::new(parting, leaf));
            view! {
                <CanvasItem arranged={leaf_key(leaf)} pointer=false>
                    <DockHeldSize dock tab={None}>
                        <DockOpened dock leaf />
                    </DockHeldSize>
                </CanvasItem>
            }
        }</ForEach>
    }
}

/// The pane that would show what is carried, over `leaf` (`whole`) or its page, while it is over the
/// middle: the pane's own row with one tab more, or the page's, which has one then. In a tab of several
/// panes it is over the one it joins, and the others are seen beside it.
#[component]
pub(super) fn DockJoined(dock: State, leaf: LeafId, whole: bool) -> NodeId {
    let joined = create_memo(move || {
        let landed = dock.joined(leaf);
        let landed = landed.filter(|landed| (*landed == leaf) == whole)?;
        let after = dock.previewed()?;
        let panes = after.tree_leaves(after.tree_of(landed)?).len();
        Some((landed, !whole && panes > 1))
    });
    view! {
        <Dynamic
            value={joined}
            fallback={|| view! {
                <Frame />
            }}
        >|(landed, beside_others): (LeafId, bool)| {
            let dock = dock;
            let opened = view! {
                <DockOpened dock leaf=landed />
            };
            match beside_others {
                false => opened,
                true => view! {
                    <Canvas arrangement={dock.arranged_after(landed)}>
                        <CanvasItem arranged={leaf_key(landed)}>{opened}</CanvasItem>
                    </Canvas>
                },
            }
        }</Dynamic>
    }
}

/// The page of `entry` in the pane `leaf`, where a drop would show it, its panels as large as they
/// were (`DockHeldSize`). Of one that was never shown, which only the drop starts, its name.
#[component]
pub(super) fn DockPageAfter(dock: State, leaf: LeafId, entry: Option<Entry>) -> NodeId {
    let Some(entry) = entry else {
        return view! {
            <Frame />
        };
    };
    if !untrack(|| dock.is_built(entry)) {
        return dock.preview.call(DockPreviewHandle::Unopened {
            title: create_memo(move || dock.entry_title(entry)),
            icons: create_memo(move || dock.entry_icons(entry)),
        });
    }
    // Seen here, though the state has yet to show it.
    dock.linger(untrack(|| dock.entry_shows(entry)));
    match entry {
        Entry::Tab(tab) => {
            let holder = dock.state.with_untracked(|state| state.locate(entry));
            view! {
                <DockTabBody
                    dock
                    leaf={holder.map_or(leaf, |(holder, _)| holder)}
                    shown={create_memo(move || Some(tab))}
                />
            }
        }
        Entry::Group(group) => view! {
            <DockGroupView dock group />
        },
    }
}

/// The window a drop where the carry is would make, following the pointer, over the dock's others.
#[component]
pub(super) fn DockWindowAfter(dock: State) -> NodeId {
    let window = create_memo(move || dock.window_after());
    let leaf = create_memo(move || window.get().map(|(_, leaf, _)| leaf));
    let rect = create_memo(move || window.get().map(|(.., rect)| rect));
    let at = create_memo(move || Some(dock.rect.get().min + rect.get()?.min.to_vec2()));
    let width = create_memo(move || rect.get().map_or(0.0, |rect| rect.width()));
    let height = create_memo(move || rect.get().map_or(0.0, |rect| rect.height()));
    view! {
        <DockCarriedLayer dock at>
            <Frame width height>
                <Dynamic
                    value={leaf}
                    fallback={|| view! {
                        <Frame />
                    }}
                >|leaf: LeafId|
                    <DockOpened dock leaf />
                </Dynamic>
            </Frame>
        </DockCarriedLayer>
    }
}

/// What a carry shows over the dock's windows with its corner `at`, while it is anywhere, to look at
/// only.
#[component]
pub(super) fn DockCarriedLayer(
    dock: State,
    at: Memo<Option<Pos2>>,
    #[prop(default = LayerLevel::Normal)] level: Prop<LayerLevel>,
    children: Child,
) -> NodeId {
    let anchor = create_memo(move || OverlayAnchor::Point(at.get().unwrap_or(Pos2::ZERO)));
    let open = create_memo(move || at.with(Option::is_some));
    let layer = NodeRef::new();
    let view = view! {
        <Overlay
            @node_ref=&layer
            anchor={anchor}
            placement={Placement::Over(0)}
            takes_input=false
            inert_below=InertBelow::Nothing
            level={level}
            contains_focus=false
            open={open}
        >
            {children}
        </Overlay>
    };
    create_effect(move || {
        if open.get() {
            untrack(|| dock.raise_window(layer));
        }
    });
    view
}

/// `leaf` of the state after a drop: its row of tabs, down its side where it has them there, and
/// the page it would show.
#[component]
fn DockOpened(dock: State, leaf: LeafId) -> NodeId {
    if dock.mode.get_untracked() == DockMode::Stacked {
        return view! {
            <DockHalfOpened dock leaf />
        };
    }
    let after = dock.previewed_last();
    let no = create_memo(|| false);
    // Of one carry, whatever makes this pane has its tabs on the same side.
    let vertical = after.with_untracked(|after| {
        let after = after.as_ref();
        after.is_some_and(|after| after.is_vertical(leaf))
    });
    let width = create_memo(move || {
        after.with(|after| {
            let after = after.as_ref().filter(|_| vertical)?;
            Some(dock.sidebar_of(after, leaf))
        })
    });
    let direction = match vertical {
        true => Direction::Horizontal,
        false => Direction::Vertical,
    };
    let page = dock.lands_in(leaf);
    let content = view! {
        <List direction spacing=0.0>
            <ListItem length={width}>
                <DockRowAfter dock leaf vertical />
            </ListItem>
            {vertical.then(|| view! {
                <ListItem length={dock.thickness}>
                    {dock.chrome.call(DockChromeHandle {
                        window: false,
                        inside: no,
                        see_through: no,
                        content: view! {
                            <Frame />
                        },
                    })}
                </ListItem>
            })}
            <ListItem grow=1.0>
                <Dynamic value={page}>|entry: Option<Entry>|
                    <DockPageAfter dock leaf entry />
                </Dynamic>
            </ListItem>
        </List>
    };
    let shape = create_memo(move || DockPlateShape {
        floating: after.with(|after| after.as_ref().is_some_and(|after| in_window(after, leaf))),
        edges: after.with(|after| match after {
            Some(after) => pane_edges(after, leaf),
            None => InsetSides::NONE,
        }),
    });
    dock.preview
        .call(DockPreviewHandle::Opening { content, shape })
}

/// The row of tabs of `leaf` of the state after a drop, to look at only.
#[component]
pub(super) fn DockRowAfter(
    dock: State,
    leaf: LeafId,
    #[prop(default = false)] vertical: bool,
) -> NodeId {
    let after = dock.previewed_last();
    let direction = match vertical {
        true => Direction::Vertical,
        false => Direction::Horizontal,
    };
    let icons_only = create_memo(move || {
        after.with(|after| {
            let after = after.as_ref();
            vertical && after.is_some_and(|after| after.is_icons_only(leaf))
        })
    });
    let read = move |entry: Entry| after.with(|after| (after.clone(), entry));
    let entries = create_memo(move || {
        after.with(|after| {
            after
                .as_ref()
                .map(|after| after.entries(leaf))
                .unwrap_or_default()
        })
    });
    let no = create_memo(|| false);
    let lit = create_memo(move || {
        after.with(|after| after.as_ref().is_some_and(|after| lines_focus(after, leaf)))
    });
    let still = create_signal(false).read_only();
    let lone = create_memo(move || entries.with(Vec::len) == 1);
    let tabs = view! {
        <List direction spacing={dock.tab_spacing}>
            <ForEach value={entries}>|entry: Entry| {
                let tab = NodeRef::new();
                let selected = create_memo(move || {
                    after.with(|after| {
                        let after = after.as_ref();
                        after.and_then(|after| after.active_entry(leaf)) == Some(entry)
                    })
                });
                let title = create_memo(move || {
                    let (after, entry) = read(entry);
                    dock.entry_title_in(after.as_deref(), entry)
                });
                let icons = create_memo(move || {
                    let (after, entry) = read(entry);
                    dock.entry_icons_in(after.as_deref(), entry)
                });
                let row = view! {
                    <ListItem
                        @node_ref={&tab}
                        shrink={move || match lone.get() {
                            true => 1.0,
                            false => 0.0,
                        }}
                    >
                        {dock.tab.call(DockTabHandle {
                            entry,
                            leaf,
                            floating: false,
                            pinned: false,
                            vertical,
                            icons_only,
                            title,
                            icons,
                            picture: create_memo(move || dock.entry_picture(entry)),
                            unread: create_memo(move || dock.entry_unread(entry)),
                            tabs: create_memo(Vec::new),
                            has_next: no,
                            selected,
                            pane_focused: lit,
                            hovered: still,
                            active: still,
                            focused: still,
                            takes: no,
                            dragged: no,
                            closable: create_memo(move || dock.entry_closable(entry)),
                            waiting: no,
                            host: None,
                            test_key: None,
                            notice: create_memo(|| None),
                            close: Callback::new(|()| {}),
                            close_label: "Close document",
                        })}
                    </ListItem>
                };
                // The tab carried is in sight in a row longer than its pane.
                create_effect(move || {
                    entries.with(|_| ());
                    if selected.get() {
                        tab.get().reveal();
                    }
                });
                row
            }</ForEach>
        </List>
    };
    let shown = create_memo(move || {
        after.with(|after| after.as_ref().and_then(|after| after.active_entry(leaf)))
    });
    let test_prefix = "dock.drop".to_owned();
    let tabs = dock.strip.call(DockStripHandle {
        direction,
        tabs,
        last: no,
        bare: create_memo(move || entries.with(Vec::is_empty)),
        menu: strip_menu(dock, entries, shown, |_| {}),
        on_scroll: Callback::default(),
        test_prefix: test_prefix.clone(),
    });
    let bar = dock.bar.call(DockBarHandle {
        window: false,
        vertical,
        icons_only,
        grip: Some(dock.grip.call(DockGripHandle {
            floating: false,
            vertical,
            locked: no,
        })),
        tabs: Some(tabs),
        title: create_memo(String::new),
        closable: create_memo(move || {
            entries.with(|entries| entries.iter().all(|entry| dock.entry_closable(*entry)))
        }),
        menu: create_memo(Vec::new),
        close: Callback::new(|()| {}),
        test_prefix,
    });
    dock.chrome.call(DockChromeHandle {
        window: false,
        inside: no,
        see_through: no,
        content: bar,
    })
}
