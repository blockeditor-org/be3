use be_lib_stable_hash::{HashMap, HashSet};
use std::any::Any;
use std::hash::Hash;
use std::rc::Rc;

use crate::base::offset::item_rect;
use crate::document::{Document, ROWS_READY};
use crate::node::{Element, FocusChild, NodeOf, Rects};
use crate::painter::Painter;
use crate::sight::Sight;
use ::beui_reactive::{KeyedItems, ScopeContext, numbered, owner_scope};
use beui_types::Direction;
use beui_types::NodeId;
use beui_types::rows::RowMetrics;
use beui_types::{InsetSides, Rect, Sides, Vec2};

const ROW_LIMIT: usize = 4096;
const ANCHOR_SLACK: f32 = 4.0;

#[derive(Clone)]
struct Row<K> {
    index: usize,
    key: K,
    node: NodeId,
    position: f32,
    length: f32,
}

pub struct VirtualListNode<K> {
    pub direction: Direction,
    keys: Vec<K>,
    indices: HashMap<K, usize>,
    sizes: HashMap<K, f32>,
    metrics: RowMetrics,
    rows: Rc<KeyedItems<K, NodeId>>,
    owner: Option<ScopeContext>,
    placed: Vec<Row<K>>,
    held: Vec<Row<K>>,
    /// The width its rows were last laid out at, across its direction.
    cross: f32,
    /// How many rows are left to make ready before one leaves (`Element::build_ready`).
    unready: usize,
    /// Those made ready so far, let go of together so that none is made of another.
    ready: Vec<K>,
    origin: Option<(K, f32)>,
    /// The row its owner keeps in place (`set_virtual_list_anchor`): while built, it is the
    /// origin the next layout lays the rows out from, so rows around it measured anew move
    /// only what is beyond them.
    anchor: Option<K>,
    overscan: f32,
}

impl<K: Clone + Hash + Eq + 'static> VirtualListNode<K> {
    fn new(build: impl Fn(K) -> NodeId + 'static) -> Self {
        Self {
            direction: Direction::Vertical,
            keys: Vec::new(),
            indices: HashMap::default(),
            sizes: HashMap::default(),
            metrics: RowMetrics::new(0, 0.0),
            rows: Rc::new(KeyedItems::new(build)),
            owner: owner_scope(),
            placed: Vec::new(),
            held: Vec::new(),
            cross: 0.0,
            unready: ROWS_READY,
            ready: Vec::new(),
            origin: None,
            anchor: None,
            overscan: 0.0,
        }
    }

    /// Answers what drops the rows of the keys gone, whose cleanups may ask for the document.
    fn set_keys(&mut self, keys: Vec<K>) -> impl FnOnce() + use<K> {
        let indices: HashMap<K, usize> = keys
            .iter()
            .enumerate()
            .map(|(index, key)| (key.clone(), index))
            .collect();
        self.sizes.retain(|key, _| indices.contains_key(key));
        let mut entries: Vec<(usize, f32)> = self
            .sizes
            .iter()
            .map(|(key, length)| (indices[key], *length))
            .collect();
        entries.sort_unstable_by_key(|(index, _)| *index);
        self.metrics = RowMetrics::measured(keys.len(), self.metrics.estimated(), entries);
        self.origin = self.origin.take().and_then(|(key, position)| {
            if indices.contains_key(&key) {
                return Some((key, position));
            }
            let head = self.placed.first()?.position;
            self.placed
                .iter()
                .find(|row| indices.contains_key(&row.key))
                .map(|row| (row.key.clone(), position + row.position - head))
        });
        self.placed.retain(|row| indices.contains_key(&row.key));
        self.held.retain(|row| indices.contains_key(&row.key));
        self.ready.retain(|key| indices.contains_key(key));
        for row in self.placed.iter_mut().chain(&mut self.held) {
            row.index = indices[&row.key];
        }
        self.held.sort_unstable_by_key(|row| row.index);
        self.keys = keys;
        self.indices = indices;
        self.unkept()
    }

    fn unkept(&self) -> impl FnOnce() + use<K> {
        let kept: Vec<K> = self
            .placed
            .iter()
            .chain(&self.held)
            .map(|row| &row.key)
            .chain(&self.ready)
            .cloned()
            .collect();
        let rows = Rc::clone(&self.rows);
        move || {
            rows.retain(&kept);
        }
    }

    fn shown(&self) -> impl Iterator<Item = &Row<K>> {
        let split = self.placed.first().map_or(self.held.len(), |head| {
            self.held.partition_point(|row| row.index < head.index)
        });
        self.held[..split]
            .iter()
            .chain(&self.placed)
            .chain(&self.held[split..])
    }

    /// Whether `row` stays built out of view: it is in use, or `revealed`, which a scroll is about to
    /// bring into view.
    fn stays(doc: &Document, revealed: Option<NodeId>, row: &Row<K>) -> bool {
        Some(row.node) == revealed || doc.row_in_use(row.node)
    }

    /// The built rows laid out beside `rows`, those the window shows.
    fn holding(&self, doc: &Document, revealed: Option<NodeId>, rows: &[Row<K>]) -> Vec<Row<K>> {
        let shown: HashSet<&K> = rows.iter().map(|row| &row.key).collect();
        let mut held: Vec<Row<K>> = self
            .placed
            .iter()
            .chain(&self.held)
            .filter(|row| !shown.contains(&row.key) && Self::stays(doc, revealed, row))
            .cloned()
            .collect();
        held.sort_unstable_by_key(|row| row.index);
        held
    }

    fn measure_held(
        &mut self,
        doc: &mut Document,
        list: NodeId,
        painter: &Painter,
        held: &mut [Row<K>],
        cross: f32,
    ) {
        for row in held {
            row.length = self.measured_row(doc, list, painter, row.index, cross).2;
        }
    }

    fn window(&self, doc: &Document, painter: &Painter, start: f32, main: f32) -> (f32, f32) {
        let state = painter.state();
        let clip = state
            .clip
            .intersect(state.space_clip)
            .intersect(state.to_local(doc.with_insets(doc.viewport_rect())));
        let (from, to) = match self.direction {
            Direction::Horizontal => (clip.left(), clip.right()),
            Direction::Vertical => (clip.top(), clip.bottom()),
        };
        let first = (from - start).max(0.0);
        let last = (to - start).min(main).max(first);
        (first, last)
    }

    /// Where what is seen of the list may start and end for a layout to show the rows shown now,
    /// where they are now, the list starting at `start`: none if it may move them.
    fn keeps_rows(
        &self,
        doc: &Document,
        painter: &Painter,
        start: f32,
        main: Option<f32>,
    ) -> Option<Sight> {
        let state = painter.state();
        let clip = state.clip.intersect(state.space_clip);
        // The window's edge isn't in the clip, so the clip's place in it is needed.
        if !state
            .to_local(doc.with_insets(doc.viewport_rect()))
            .contains_rect(clip)
        {
            return None;
        }
        let (head, tail) = (self.placed.first()?, self.placed.last()?);
        let end = tail.position + tail.length;
        let bound = main.unwrap_or(self.metrics.total());
        let (first, last) = (head.index == 0, tail.index + 1 == self.metrics.count());
        if first && head.position != 0.0 || last && end != bound {
            return None;
        }
        let ahead = self.overscan;
        Some(Sight::within_rows(
            self.direction,
            (
                match first {
                    true => f32::NEG_INFINITY,
                    false => start + head.position + ahead,
                },
                start + head.position + head.length + ahead,
            ),
            (
                start + tail.position - ahead,
                match end >= bound {
                    true => f32::INFINITY,
                    false => start + end - ahead,
                },
            ),
        ))
    }

    fn build(&self, doc: &mut Document, list: NodeId, key: K) -> NodeId {
        if let Some(node) = self.rows.get(&key) {
            return node;
        }
        let rows = self.rows.clone();
        let owner = self.owner.clone().filter(ScopeContext::is_alive);
        doc.build_within(list, move || match owner {
            Some(owner) => owner.run(|| rows.entry_owned(key)),
            None => rows.entry_owned(key),
        })
    }

    fn measured_row(
        &mut self,
        doc: &mut Document,
        list: NodeId,
        painter: &Painter,
        index: usize,
        cross: f32,
    ) -> (K, NodeId, f32) {
        let key = self.keys[index].clone();
        let node = self.build(doc, list, key.clone());
        let offer = self.direction.axes(f32::INFINITY, cross);
        let length = self
            .direction
            .main(crate::layout::measure(doc, painter, node, offer));
        self.metrics.record(index, length);
        self.sizes.insert(key.clone(), length);
        (key, node, length)
    }

    fn anchor(&mut self, window: (f32, f32), at_start: bool) -> (usize, f32) {
        let (first, last) = window;
        let slack = (last - first) + ANCHOR_SLACK * self.metrics.estimated().max(1.0);
        if !at_start
            && let Some((key, position)) = &self.origin
            && let Some(&index) = self.indices.get(key)
            && *position >= first - slack
            && *position <= last + slack
        {
            return (index, *position);
        }
        let index = self.metrics.index_at(first);
        (index, self.metrics.position(index))
    }

    fn realize(
        &mut self,
        doc: &mut Document,
        list: NodeId,
        painter: &Painter,
        window: (f32, f32),
        main: Option<f32>,
        cross: f32,
    ) -> f32 {
        if self.metrics.count() == 0 || window.1 <= window.0 {
            self.origin = None;
            let mut held = self.holding(doc, doc.revealed_in(list), &[]);
            self.measure_held(doc, list, painter, &mut held, cross);
            for row in &mut held {
                row.position = self.metrics.position(row.index);
            }
            self.keep(doc, Vec::new(), held);
            return 0.0;
        }
        let at_start = window.0 <= 0.0;
        let window = (
            (window.0 - self.overscan).max(0.0),
            (window.1 + self.overscan).min(main.unwrap_or(f32::INFINITY)),
        );
        self.let_go(doc, list, window);
        let pinned = doc.pinned_to_end() == Some(self.direction);
        let before = self.metrics.total();
        let mut rows = match pinned {
            true => self.rows_from_end(doc, list, painter, window, main.unwrap_or(before), cross),
            false => self.rows_from_anchor(doc, list, painter, window, main, cross, at_start),
        };
        // Rows shorter than their estimates can end the list above the window. A scroll stops at its
        // end, so the rows there are the ones that show.
        if rows.is_empty() {
            let end = self.metrics.total();
            let window = (end - (window.1 - window.0), end);
            rows = self.rows_from_end(doc, list, painter, window, end, cross);
        }
        let mut held = self.holding(doc, doc.revealed_in(list), &rows);
        self.measure_held(doc, list, painter, &mut held, cross);
        // The origin, which the next layout lays the rows out from, is the anchor while it is
        // built, else the first row built. The shift is the origin's: how far the rows measured
        // so far moved it. The rows are placed where it puts them, which is where they settle,
        // and the offset takes it up so they stay where they are shown.
        let origin = self
            .anchor
            .as_ref()
            .and_then(|anchor| rows.iter().find(|row| row.key == *anchor))
            .or(rows.first());
        let shift = match origin {
            Some(row) => {
                let wanted = self.metrics.position(row.index);
                self.origin = Some((row.key.clone(), wanted));
                wanted - row.position
            }
            None => {
                self.origin = None;
                0.0
            }
        };
        for row in &mut rows {
            row.position += shift;
        }
        for row in &mut held {
            row.position = self.metrics.position(row.index);
        }
        // The next layout goes to the row being revealed: laid out from that one, the rows it
        // measures there leave it in view. A layout measures every row its window shows and moves
        // none of them, so however far one scroll of one list goes, it settles in five while its
        // window needs fewer than `ROW_LIMIT` rows: one goes, one measures, one measures a row that
        // shows by less than the pixel the window is rounded to (which then covers that edge), one
        // stops at the end of a list its rows made shorter, and one shows it.
        if let Some(revealed) = doc.revealed_in(list)
            && let Some(row) = rows.iter().chain(&held).find(|row| row.node == revealed)
        {
            self.origin = Some((row.key.clone(), row.position));
        }
        self.keep(doc, rows, held);
        shift
    }

    fn rows_from_end(
        &mut self,
        doc: &mut Document,
        list: NodeId,
        painter: &Painter,
        window: (f32, f32),
        end: f32,
        cross: f32,
    ) -> Vec<Row<K>> {
        let (first, last) = window;
        let mut rows = Vec::new();
        let (mut cursor, mut at, mut scanned) = (end, self.metrics.count(), 0);
        while at > 0 && cursor > first && scanned < ROW_LIMIT {
            at -= 1;
            scanned += 1;
            let (key, node, length) = self.measured_row(doc, list, painter, at, cross);
            cursor -= length;
            if cursor < last {
                rows.push(Row {
                    index: at,
                    key,
                    node,
                    position: cursor,
                    length,
                });
            }
        }
        rows.reverse();
        rows
    }

    #[allow(clippy::too_many_arguments)]
    fn rows_from_anchor(
        &mut self,
        doc: &mut Document,
        list: NodeId,
        painter: &Painter,
        window: (f32, f32),
        main: Option<f32>,
        cross: f32,
        at_start: bool,
    ) -> Vec<Row<K>> {
        let (first, last) = window;
        let (index, position) = self.anchor(window, at_start);
        let before = self.metrics.total();
        let mut below = Vec::new();
        let (mut cursor, mut at, mut scanned) = (position, index, 0);
        while at < self.metrics.count() && cursor < self.reach(last, main) && scanned < ROW_LIMIT {
            let estimate = self.metrics.height(at);
            let row = match cursor + estimate > first {
                true => Some(self.measured_row(doc, list, painter, at, cross)),
                false => None,
            };
            let length = row.as_ref().map_or(estimate, |(_, _, length)| *length);
            if let Some((key, node, _)) = row
                && cursor + length > first
            {
                below.push(Row {
                    index: at,
                    key,
                    node,
                    position: cursor,
                    length,
                });
            }
            cursor += length;
            at += 1;
            scanned += 1;
        }
        let shrunk = (before - self.metrics.total()).max(0.0);
        let deficit = match at >= self.metrics.count() {
            true => (last - cursor).clamp(0.0, shrunk),
            false => 0.0,
        };
        let mut above = Vec::new();
        let (mut cursor, mut at, mut scanned) = (position, index, 0);
        while at > 0 && cursor > first - deficit && scanned < ROW_LIMIT {
            at -= 1;
            scanned += 1;
            let estimate = self.metrics.height(at);
            let row = match cursor - estimate < last {
                true => Some(self.measured_row(doc, list, painter, at, cross)),
                false => None,
            };
            let length = row.as_ref().map_or(estimate, |(_, _, length)| *length);
            cursor -= length;
            if let Some((key, node, _)) = row
                && cursor < last
            {
                above.push(Row {
                    index: at,
                    key,
                    node,
                    position: cursor,
                    length,
                });
            }
        }
        above.reverse();
        above.extend(below);
        let mut rows = above;
        let end = self.metrics.total();
        let main = main.map_or(end, |main| main.min(end));
        let shifted = self.edge_shift(&rows, (first, last.min(main)), main);
        if shifted != 0.0 {
            for row in &mut rows {
                row.position += shifted;
            }
        }
        rows
    }

    fn reach(&self, last: f32, main: Option<f32>) -> f32 {
        match main {
            Some(_) => last,
            None => last.min(self.metrics.total()),
        }
    }

    fn edge_shift(&self, rows: &[Row<K>], window: (f32, f32), main: f32) -> f32 {
        let (Some(head), Some(tail)) = (rows.first(), rows.last()) else {
            return 0.0;
        };
        let (first, last) = window;
        if head.index == 0 && first <= 0.0 {
            return -head.position;
        }
        if tail.index + 1 == self.metrics.count() && last >= main {
            return main - (tail.position + tail.length);
        }
        0.0
    }

    /// Lets go of the rows that are nowhere near `window`, for those that come to be made of them.
    fn let_go(&mut self, doc: &mut Document, list: NodeId, (first, last): (f32, f32)) {
        let revealed = doc.revealed_in(list);
        let gone = |row: &Row<K>| {
            let out = row.position + row.length < first || row.position > last;
            out && !Self::stays(doc, revealed, row)
        };
        let before = self.placed.len();
        self.placed.retain(|row| !gone(row));
        if self.placed.len() != before {
            self.end_readying();
            doc.lend(self.unkept());
        }
    }

    /// The next row to make ahead, beyond those in view: none where that is fewer than all of them,
    /// as in a list that fits, until it grows.
    fn next_ready(&self) -> Option<&K> {
        let last = self.placed.last().filter(|_| self.unready > 0)?.index;
        self.keys.get(last + ROWS_READY)?;
        self.keys.get(last + 1 + ROWS_READY - self.unready)
    }

    fn end_readying(&mut self) {
        self.unready = 0;
        self.ready.clear();
    }

    fn keep(&mut self, doc: &mut Document, rows: Vec<Row<K>>, held: Vec<Row<K>>) {
        let kept: HashSet<&K> = rows.iter().chain(&held).map(|row| &row.key).collect();
        if (self.placed.iter()).any(|row| !kept.contains(&row.key)) {
            self.end_readying();
        }
        self.placed = rows;
        self.held = held;
        doc.lend(self.unkept());
    }
}

impl<K: Clone + Hash + Eq + 'static> Element for VirtualListNode<K> {
    fn measure(&self, doc: &mut Document, painter: &Painter, available: Vec2) -> Vec2 {
        let (_, cross) = self.direction.main_and_cross(available);
        let offer = self.direction.axes(f32::INFINITY, cross);
        let content = self
            .shown()
            .map(|row| {
                let size = crate::layout::measure(doc, painter, row.node, offer);
                self.direction.main_and_cross(size).1
            })
            .fold(0.0_f32, f32::max);
        self.direction.axes(self.metrics.total(), content)
    }

    fn layout(&mut self, doc: &mut Document, painter: &Painter, rect: Rect, out: &Rects) {
        let Some(node) = doc.laying_out() else {
            return;
        };
        let (main, cross) = self.direction.main_and_cross(rect.size());
        let start = self.direction.main(rect.min.to_vec2());
        let total = self.metrics.total();
        let main = (doc.pixel_grid().snap(total) != main).then_some(main);
        let window = self.window(doc, painter, start, main.unwrap_or(f32::INFINITY));
        let shift = self.realize(doc, node, painter, window, main, cross);
        if window.0 > 0.0 || window.1 < self.metrics.total() {
            match self.keeps_rows(doc, painter, start, main) {
                _ if shift != 0.0 => painter.ctx().note_space_read(),
                Some(sight) => doc.limit_sight(node, sight),
                None => painter.ctx().note_space_read(),
            }
        }
        let grid = doc.pixel_grid();
        for row in self.shown() {
            let placed = item_rect(
                self.direction,
                rect,
                start + grid.snap(row.position),
                row.length,
            );
            let placed = crate::layout::stretched(
                doc,
                painter,
                row.node,
                placed,
                self.direction == Direction::Vertical,
                self.direction == Direction::Horizontal,
            );
            crate::layout::layout(doc, painter, row.node, placed, out);
        }
        doc.arena.adopt_children(node);
        if self.metrics.total() != total {
            doc.invalidate_after_layout(node);
        }
        doc.report_anchor_shift(shift);
        self.cross = cross;
        if self.next_ready().is_some() {
            doc.ready_rows(node);
        }
    }

    fn unplaced(&mut self, doc: &mut Document) {
        self.origin = None;
        let held = self.holding(doc, None, &[]);
        self.keep(doc, Vec::new(), held);
    }

    fn paint(&self, doc: &Document, painter: &Painter, rects: &Rects, _rect: Rect) {
        crate::paint::paint_children(doc, painter, rects, self);
    }

    fn pointer_children(&self, doc: &Document) -> Vec<NodeId> {
        doc.raised_last(self.children())
    }

    fn children(&self) -> Vec<NodeId> {
        self.shown().map(|row| row.node).collect()
    }

    /// The cross direction's, which reach every row; its rows' ends are where it is scrolled to.
    fn pass_insets(&self, _doc: &Document, offered: Sides, offer: &mut dyn FnMut(NodeId, Sides)) {
        let across = InsetSides::across(self.direction).of(offered);
        if across == Sides::ZERO {
            return;
        }
        for row in self.shown() {
            offer(row.node, across);
        }
    }

    fn remove_child(&mut self, child: NodeId) {
        self.placed.retain(|row| row.node != child);
        self.held.retain(|row| row.node != child);
    }

    fn focus_children(&self) -> Option<Vec<FocusChild>> {
        let mut rows: Vec<&Row<K>> = self.shown().collect();
        rows.sort_unstable_by_key(|row| row.index);
        let mut children = Vec::with_capacity(rows.len() * 2 + 1);
        let mut next = 0;
        for row in rows {
            if row.index > next {
                children.push(FocusChild::Unbuilt(next..row.index));
            }
            children.push(FocusChild::Node(row.node));
            next = row.index + 1;
        }
        if next < self.metrics.count() {
            children.push(FocusChild::Unbuilt(next..self.metrics.count()));
        }
        Some(children)
    }

    fn build_for_focus(&mut self, doc: &mut Document, id: NodeId, index: usize) -> Option<NodeId> {
        if let Some(row) = self.shown().find(|row| row.index == index) {
            return Some(row.node);
        }
        let key = self.keys.get(index)?.clone();
        let node = self.build(doc, id, key.clone());
        let drift = self.placed.first().map_or(0.0, |head| {
            head.position - self.metrics.position(head.index)
        });
        let row = Row {
            index,
            key,
            node,
            position: self.metrics.position(index) + drift,
            length: self.metrics.height(index),
        };
        let at = self.held.partition_point(|held| held.index < index);
        self.held.insert(at, row);
        Some(node)
    }

    fn release_for_focus(&mut self, child: NodeId) -> Option<Box<dyn FnOnce()>> {
        let before = self.held.len();
        self.held.retain(|row| row.node != child);
        (self.held.len() != before).then(|| Box::new(self.unkept()) as Box<dyn FnOnce()>)
    }

    fn build_ready(&mut self, doc: &mut Document, id: NodeId, painter: &Painter) -> bool {
        let Some(key) = self.next_ready().cloned() else {
            if !self.ready.is_empty() {
                self.ready.clear();
                self.unready = ROWS_READY;
                doc.lend(self.unkept());
            }
            return false;
        };
        self.unready -= 1;
        let node = self.build(doc, id, key.clone());
        let offer = self.direction.axes(f32::INFINITY, self.cross);
        crate::layout::measure(doc, painter, node, offer);
        self.ready.push(key);
        if self.unready > 0 {
            return true;
        }
        self.end_readying();
        doc.lend(self.unkept());
        false
    }

    fn kind(&self) -> &'static str {
        "virtual list"
    }

    fn detail(&self) -> Option<String> {
        let horizontal = (self.direction == Direction::Horizontal).then_some("horizontal");
        let realized = self.placed.first().map(|row| {
            format!(
                "{}..{} of {}",
                row.index,
                row.index + self.placed.len(),
                self.metrics.count()
            )
        });
        let detail = [horizontal.map(str::to_string), realized]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        (!detail.is_empty()).then_some(detail)
    }

    fn properties(&self) -> Vec<(&'static str, String)> {
        vec![
            ("direction", format!("{:?}", self.direction)),
            ("rows", self.metrics.count().to_string()),
            ("realized", self.placed.len().to_string()),
            ("held out of view", self.held.len().to_string()),
            ("estimated row length", self.metrics.estimated().to_string()),
        ]
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Document {
    pub fn create_virtual_list<K: Clone + Hash + Eq + 'static>(
        &mut self,
        build: impl Fn(K, usize) -> NodeId + 'static,
    ) -> NodeOf<VirtualListNode<(K, usize)>> {
        self.arena
            .insert(VirtualListNode::new(move |(key, repeat): (K, usize)| {
                build(key, repeat)
            }))
    }

    pub fn set_virtual_list_direction<K: Clone + Hash + Eq + 'static>(
        &mut self,
        list: NodeOf<VirtualListNode<(K, usize)>>,
        direction: Direction,
    ) {
        if self
            .arena
            .get_as::<VirtualListNode<(K, usize)>>(list)
            .direction
            == direction
        {
            return;
        }
        let node = self.arena.get_mut_as::<VirtualListNode<(K, usize)>>(list);
        node.direction = direction;
        node.origin = None;
    }

    pub fn set_virtual_list_keys<K: Clone + Hash + Eq + 'static>(
        &mut self,
        list: NodeOf<VirtualListNode<(K, usize)>>,
        keys: Vec<K>,
    ) {
        let keys = numbered(keys);
        if self.arena.get_as::<VirtualListNode<(K, usize)>>(list).keys == keys {
            return;
        }
        let node = self.arena.get_mut_as::<VirtualListNode<(K, usize)>>(list);
        let gone = node.set_keys(keys);
        self.lend(gone);
    }

    pub fn virtual_list_offset<K: Clone + Hash + Eq + 'static>(
        &self,
        list: NodeId,
        key: &K,
    ) -> Option<f32> {
        let list = self.arena.kind_of::<VirtualListNode<(K, usize)>>(list)?;
        let node = self.arena.get_as(list);
        let index = *node.indices.get(&(key.clone(), 0))?;
        Some(node.metrics.position(index))
    }

    /// Names the row of `key` as the one the list keeps in place as rows around it are measured
    /// anew, in place of the first row it builds; `None` goes back to that.
    pub fn set_virtual_list_anchor<K: Clone + Hash + Eq + 'static>(
        &mut self,
        list: NodeOf<VirtualListNode<(K, usize)>>,
        key: Option<K>,
    ) {
        let anchor = key.map(|key| (key, 0));
        self.arena
            .get_mut_as::<VirtualListNode<(K, usize)>>(list)
            .anchor = anchor;
    }

    pub fn set_virtual_list_overscan<K: Clone + Hash + Eq + 'static>(
        &mut self,
        list: NodeOf<VirtualListNode<(K, usize)>>,
        overscan: f32,
    ) {
        let overscan = overscan.max(0.0);
        if self
            .arena
            .get_as::<VirtualListNode<(K, usize)>>(list)
            .overscan
            == overscan
        {
            return;
        }
        self.arena
            .get_mut_as::<VirtualListNode<(K, usize)>>(list)
            .overscan = overscan;
    }

    pub fn set_virtual_list_item_size<K: Clone + Hash + Eq + 'static>(
        &mut self,
        list: NodeOf<VirtualListNode<(K, usize)>>,
        item_size: f32,
    ) {
        let item_size = item_size.max(0.0);
        if self
            .arena
            .get_as::<VirtualListNode<(K, usize)>>(list)
            .metrics
            .estimated()
            == item_size
        {
            return;
        }
        let node = self.arena.get_mut_as::<VirtualListNode<(K, usize)>>(list);
        node.sizes.clear();
        node.metrics = RowMetrics::new(node.metrics.count(), item_size);
    }
}
