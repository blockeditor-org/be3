//! The native `Selectable`: a composition over `Interactive` that draws its own selection over
//! the text nodes and long lists under it (`beui_view::selection`).

use be_lib_graphemes::word_around;
use be_lib_stable_hash::HashMap;
use be_lib_window_system::clip::Clip;
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use crate::actions::Chord;
use crate::drag_on::{DragOn, WORD_CLICKS};
use crate::secrets::Copies;
use crate::selectable::SelectionMark;
use beui_view::primitives::*;
use beui_view::reactive::KeyAt;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::selection::{
    RowKey, RowWatcher, SelectableRows, SelectionItem, rows_of, scroll_toward, selection_items,
    side_by_side, texts_under,
};
use beui_view::types::CaretHandle;
use beui_view::types::KeyPhase;
use beui_view::types::{Area, Claim};
use beui_view::types::{FingerClaim, KeyPress, PointerPress};
use beui_view::types::{Pos2, Rect, Vec2};
use beui_view::types::{handle_reached, on_handle, toolbar_anchor};

const END: usize = usize::MAX;
const AUTOSCROLL_RATE: f32 = 0.5;

#[derive(Clone, PartialEq, Debug)]
enum Spot {
    Text(NodeId),
    Row {
        list: NodeId,
        key: RowKey,
        part: usize,
    },
}

#[derive(Clone, PartialEq, Debug)]
struct Caret {
    spot: Spot,
    index: usize,
}

impl Caret {
    fn text(text: NodeId, index: usize) -> Self {
        Self {
            spot: Spot::Text(text),
            index,
        }
    }

    fn row(list: NodeId, key: RowKey, part: usize, index: usize) -> Self {
        Self {
            spot: Spot::Row { list, key, part },
            index,
        }
    }

    fn at(&self, index: usize) -> Self {
        Self {
            spot: self.spot.clone(),
            index,
        }
    }
}

type Order = (usize, usize, usize, usize);

type Ordered = (Caret, Caret, Order, Order);

type Bound = (RowKey, usize, usize);

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Unit {
    #[default]
    Character,
    Word,
    Text,
}

impl Unit {
    /// What a press that is the `clicks`th in a row selects.
    fn clicked(clicks: u32) -> Self {
        match clicks {
            0 | 1 => Self::Character,
            2 => Self::Word,
            _ => Self::Text,
        }
    }
}

#[derive(Clone)]
struct Grab {
    fixed: Caret,
    offset: Vec2,
    /// The one the finger holds.
    handle: CaretHandle,
}

#[derive(Clone)]
struct Coverage {
    from: Option<Bound>,
    to: Option<Bound>,
}

#[derive(Clone, Copy)]
pub struct State(Stored<Inner>);

impl Default for State {
    fn default() -> Self {
        Self(store(Inner::default()))
    }
}

#[derive(Default)]
struct Inner {
    region: NodeRef,
    anchor: RefCell<Option<Caret>>,
    focus: RefCell<Option<Caret>>,
    on_mark: Cell<Callback<SelectionMark>>,
    copies: Cell<Copies>,
    touch: Cell<bool>,
    grab: RefCell<Option<Grab>>,
    unit: Cell<Unit>,
    origin: RefCell<Option<(Caret, Caret)>>,
    painted: RefCell<Vec<NodeId>>,
    handled: RefCell<Vec<NodeId>>,
    covered: RefCell<HashMap<NodeId, Option<Coverage>>>,
    watcher: RefCell<Option<Rc<dyn RowWatcher>>>,
}

struct Watcher(State);

impl RowWatcher for Watcher {
    fn row_shown(&self, list: NodeId, row: NodeId, key: RowKey) {
        if self.0.0.try_value().is_some() {
            self.0.paint_row(list, row, &key);
        }
    }

    fn keys_changed(&self, list: NodeId, previous: &[RowKey]) {
        if self.0.0.try_value().is_some() {
            self.0.clamp(list, previous);
        }
    }
}

struct Candidate {
    text: NodeId,
    spot: Spot,
}

impl State {
    fn items(&self) -> Vec<SelectionItem> {
        let items = self
            .0
            .value()
            .region
            .try_get()
            .map_or_else(Vec::new, selection_items);
        for item in &items {
            if let SelectionItem::Rows(_, rows) = item {
                rows.watch(&self.watcher());
            }
        }
        items
    }

    fn watcher(&self) -> Rc<dyn RowWatcher> {
        let inner = self.0.value();
        let mut watcher = inner.watcher.borrow_mut();
        Rc::clone(watcher.get_or_insert_with(|| Rc::new(Watcher(*self)) as Rc<dyn RowWatcher>))
    }

    fn anchor(&self) -> Option<Caret> {
        self.0.value().anchor.borrow().clone()
    }

    fn focus(&self) -> Option<Caret> {
        self.0.value().focus.borrow().clone()
    }

    fn candidates(items: &[SelectionItem]) -> Vec<Candidate> {
        let mut found = Vec::new();
        for item in items {
            match item {
                SelectionItem::Text(text) => found.push(Candidate {
                    text: *text,
                    spot: Spot::Text(*text),
                }),
                SelectionItem::Rows(list, rows) => {
                    for (key, row) in rows.shown() {
                        for (part, text) in texts_under(row).into_iter().enumerate() {
                            found.push(Candidate {
                                text,
                                spot: Spot::Row {
                                    list: *list,
                                    key: key.clone(),
                                    part,
                                },
                            });
                        }
                    }
                }
            }
        }
        found
    }

    fn caret_at(&self, pos: Pos2) -> Option<Caret> {
        let items = self.items();
        let nearest = Self::candidates(&items)
            .into_iter()
            .filter_map(|candidate| Some((distance(window_rect(candidate.text)?, pos), candidate)))
            .min_by(|(left, _), (right, _)| left.total_cmp(right))?
            .1;
        let index = measure_text(nearest.text)
            .get_untracked()?
            .index_at(pos)?
            .min(nearest.text.text().len());
        Some(Caret {
            spot: nearest.spot,
            index,
        })
    }

    fn resolve(caret: &Caret) -> Option<(NodeId, usize)> {
        let text = match &caret.spot {
            Spot::Text(text) => *text,
            Spot::Row { list, key, part } => {
                let (_, row) = rows_of(*list)?
                    .shown()
                    .into_iter()
                    .find(|(shown, _)| shown == key)?;
                let texts = texts_under(row);
                match *part {
                    END => *texts.last()?,
                    part => *texts.get(part)?,
                }
            }
        };
        let content = text.text();
        Some((text, floor(&content, caret.index)))
    }

    fn content(caret: &Caret) -> Option<String> {
        Self::resolve(caret).map(|(text, _)| text.text())
    }

    /// Whether `pos` is on a line of its text rather than beside or between them.
    fn on_text(&self, pos: Pos2) -> bool {
        let Some((start, end)) = self.word_at(pos) else {
            return false;
        };
        let (Some(start), Some(end)) = (self.caret_rect(&start), self.caret_rect(&end)) else {
            return false;
        };
        // A word broken over two lines reaches across them.
        start.union(end).contains(pos)
    }

    fn word_at(&self, pos: Pos2) -> Option<(Caret, Caret)> {
        let caret = self.caret_at(pos)?;
        let (start, end) = word_around(Self::content(&caret)?.as_bytes(), caret.index, |_| false);
        Some((caret.at(start), caret.at(end)))
    }

    fn unit_at(&self, pos: Pos2, unit: Unit) -> Option<(Caret, Caret)> {
        match unit {
            Unit::Character => self.caret_at(pos).map(|caret| (caret.clone(), caret)),
            Unit::Word => self.word_at(pos),
            Unit::Text => {
                let caret = self.caret_at(pos)?;
                let end = Self::content(&caret)?.len();
                Some((caret.at(0), caret.at(end)))
            }
        }
    }

    fn caret_rect(&self, caret: &Caret) -> Option<Rect> {
        let (text, index) = Self::resolve(caret)?;
        measure_text(text).get_untracked()?.caret_rect(index, 0.0)
    }

    fn caret_scale(caret: &Caret) -> f32 {
        Self::resolve(caret)
            .and_then(|(text, _)| measure_text(text).get_untracked())
            .map_or(1.0, |geometry| geometry.scale())
    }

    pub(super) fn toolbar_rect(&self) -> Option<Rect> {
        let items = self.items();
        let (start, end, ..) = self.ordered(&items)?;
        if start == end {
            return None;
        }
        let first = self.caret_rect(&start)?;
        let last = self.caret_rect(&end)?;
        Some(toolbar_anchor(first.union(last), Self::caret_scale(&end)))
    }

    fn order(items: &[SelectionItem], caret: &Caret) -> Option<Order> {
        match &caret.spot {
            Spot::Text(text) => items
                .iter()
                .position(|item| matches!(item, SelectionItem::Text(held) if held == text))
                .map(|at| (at, 0, 0, caret.index)),
            Spot::Row { list, key, part } => {
                items.iter().enumerate().find_map(|(at, item)| match item {
                    SelectionItem::Rows(held, rows) if held == list => {
                        Some((at, rows.index_of(key)?, *part, caret.index))
                    }
                    _ => None,
                })
            }
        }
    }

    fn ordered(&self, items: &[SelectionItem]) -> Option<Ordered> {
        let (anchor, focus) = (self.anchor()?, self.focus()?);
        let (from, to) = (Self::order(items, &anchor)?, Self::order(items, &focus)?);
        match from <= to {
            true => Some((anchor, focus, from, to)),
            false => Some((focus, anchor, to, from)),
        }
    }

    fn selected(&self, pos: Pos2) -> bool {
        let items = self.items();
        let (Some((start, end, from, to)), Some(caret)) =
            (self.ordered(&items), self.caret_at(pos))
        else {
            return false;
        };
        let Some(at) = Self::order(&items, &caret) else {
            return false;
        };
        from <= at && at <= to && start != end
    }

    fn text_range(text: NodeId, ordered: &Ordered) -> Range<usize> {
        let (start, end, ..) = ordered;
        let begin = match start.spot == Spot::Text(text) {
            true => start.index,
            false => 0,
        };
        let finish = match end.spot == Spot::Text(text) {
            true => end.index,
            false => text.text().len(),
        };
        begin..finish
    }

    fn plain_ranges(
        items: &[SelectionItem],
        ordered: Option<&Ordered>,
    ) -> Vec<(NodeId, Range<usize>)> {
        let Some(ordered) = ordered.filter(|(start, end, ..)| start != end) else {
            return Vec::new();
        };
        let (_, _, from, to) = ordered;
        items
            .iter()
            .enumerate()
            .filter(|(at, _)| (from.0..=to.0).contains(at))
            .filter_map(|(_, item)| match item {
                SelectionItem::Text(text) => Some((*text, Self::text_range(*text, ordered))),
                SelectionItem::Rows(..) => None,
            })
            .filter(|(_, range)| !range.is_empty())
            .collect()
    }

    fn coverage(at: usize, ordered: Option<&Ordered>) -> Option<Coverage> {
        let (start, end, from, to) = ordered?;
        if start == end || at < from.0 || at > to.0 {
            return None;
        }
        let bound = |caret: &Caret, order: &Order| match &caret.spot {
            Spot::Row { key, part, .. } if order.0 == at => Some((key.clone(), *part, caret.index)),
            _ => None,
        };
        Some(Coverage {
            from: bound(start, from),
            to: bound(end, to),
        })
    }

    fn bounds(rows: &dyn SelectableRows, coverage: &Coverage) -> Option<(Order, Order)> {
        let place = |bound: &Bound| {
            rows.index_of(&bound.0)
                .map(|row| (0, row, bound.1, bound.2))
        };
        let from = match &coverage.from {
            Some(bound) => place(bound)?,
            None => (0, 0, 0, 0),
        };
        let to = match &coverage.to {
            Some(bound) => place(bound)?,
            None => (0, END, END, END),
        };
        Some((from, to))
    }

    fn row_range(
        rows: &dyn SelectableRows,
        coverage: &Coverage,
        row: usize,
        part: usize,
    ) -> Option<Range<usize>> {
        let ((_, from_row, from_part, from_index), (_, to_row, to_part, to_index)) =
            Self::bounds(rows, coverage)?;
        let at = (row, part);
        if at < (from_row, from_part) || at > (to_row, to_part) {
            return None;
        }
        let begin = match at == (from_row, from_part) {
            true => from_index,
            false => 0,
        };
        let finish = match at == (to_row, to_part) {
            true => to_index,
            false => END,
        };
        (begin < finish).then_some(begin..finish)
    }

    fn unbuilt_range(rows: &dyn SelectableRows, coverage: &Coverage, row: usize) -> Range<usize> {
        let Some(((_, from_row, from_part, from_index), (_, to_row, to_part, to_index))) =
            Self::bounds(rows, coverage)
        else {
            return 0..0;
        };
        let begin = match (from_row == row, from_part) {
            (true, 0) => from_index,
            (true, _) => END,
            (false, _) => 0,
        };
        let finish = match (to_row == row, to_part) {
            (true, 0) => to_index,
            _ => END,
        };
        begin..finish
    }

    fn paint_row(&self, list: NodeId, row: NodeId, key: &RowKey) {
        let coverage = self
            .0
            .value()
            .covered
            .borrow()
            .get(&list)
            .cloned()
            .flatten();
        let on_mark = self.0.value().on_mark.get();
        let rows = coverage.as_ref().and_then(|_| rows_of(list));
        let index = rows.as_ref().and_then(|rows| rows.index_of(key));
        for (part, text) in texts_under(row).into_iter().enumerate() {
            let range = match (&coverage, &rows, index) {
                (Some(coverage), Some(rows), Some(index)) => {
                    Self::row_range(rows.as_ref(), coverage, index, part)
                }
                _ => None,
            };
            on_mark.call(SelectionMark::Text { text, range });
        }
    }

    pub(super) fn paint(&self) {
        let items = self.items();
        let ordered = self.ordered(&items);
        let ranges = Self::plain_ranges(&items, ordered.as_ref());
        let on_mark = self.0.value().on_mark.get();
        let previous = std::mem::take(&mut *self.0.value().painted.borrow_mut());
        for text in previous {
            if text.exists() && !ranges.iter().any(|(held, _)| *held == text) {
                on_mark.call(SelectionMark::Text { text, range: None });
            }
        }
        for (text, range) in &ranges {
            on_mark.call(SelectionMark::Text {
                text: *text,
                range: Some(range.clone()),
            });
        }
        *self.0.value().painted.borrow_mut() = ranges.into_iter().map(|(text, _)| text).collect();

        let covered = items
            .iter()
            .enumerate()
            .filter_map(|(at, item)| match item {
                SelectionItem::Rows(list, _) => Some((*list, Self::coverage(at, ordered.as_ref()))),
                SelectionItem::Text(_) => None,
            })
            .collect();
        *self.0.value().covered.borrow_mut() = covered;
        for item in &items {
            if let SelectionItem::Rows(list, rows) = item {
                for (key, row) in rows.shown() {
                    self.paint_row(*list, row, &key);
                }
            }
        }

        let previous = std::mem::take(&mut *self.0.value().handled.borrow_mut());
        for text in previous {
            if text.exists() {
                on_mark.call(SelectionMark::Handles {
                    text,
                    handles: Vec::new(),
                });
            }
        }
        let resolved: Vec<(CaretHandle, NodeId, usize)> = self
            .handles(&items)
            .iter()
            .filter_map(|(handle, caret)| {
                let (text, index) = Self::resolve(caret)?;
                Some((*handle, text, index))
            })
            .collect();
        let mut handled: Vec<NodeId> = Vec::new();
        for (_, text, _) in &resolved {
            if !handled.contains(text) {
                handled.push(*text);
            }
        }
        for text in &handled {
            let on_text = resolved
                .iter()
                .filter(|(_, held, _)| held == text)
                .map(|(handle, _, index)| (*index, *handle))
                .collect();
            on_mark.call(SelectionMark::Handles {
                text: *text,
                handles: on_text,
            });
        }
        *self.0.value().handled.borrow_mut() = handled;
    }

    fn handles(&self, items: &[SelectionItem]) -> Vec<(CaretHandle, Caret)> {
        if !self.0.value().touch.get() {
            return Vec::new();
        }
        match self.ordered(items) {
            Some((start, end, ..)) if start != end => {
                vec![(CaretHandle::Start, start), (CaretHandle::End, end)]
            }
            _ => Vec::new(),
        }
    }

    fn handle_at(&self, pos: Pos2) -> Option<(CaretHandle, Caret)> {
        let items = self.items();
        self.handles(&items)
            .into_iter()
            .filter_map(|(handle, caret)| {
                let rect = self.caret_rect(&caret)?;
                let distance = handle_reached(rect, handle, Self::caret_scale(&caret), pos)?;
                Some((handle, caret, distance))
            })
            .min_by(|left, right| left.2.total_cmp(&right.2))
            .map(|(handle, caret, _)| (handle, caret))
    }

    fn on_handle(&self, pos: Pos2) -> bool {
        let handles = self.handles(&self.items());
        handles.into_iter().any(|(handle, caret)| {
            let scale = Self::caret_scale(&caret);
            self.caret_rect(&caret)
                .is_some_and(|rect| on_handle(rect, handle, scale, pos))
        })
    }

    /// The end `grab` drags, at `caret`: a letter from the other end once it would cross it, or
    /// nowhere if no letter of that text is there.
    fn kept(&self, grab: &Grab, caret: Caret) -> Option<Caret> {
        let items = self.items();
        let fixed = &grab.fixed;
        let (first, last) = match grab.handle {
            CaretHandle::Start => (&caret, fixed),
            _ => (fixed, &caret),
        };
        if precedes(&items, first, last) {
            return Some(caret);
        }
        let content = Self::content(fixed)?;
        let index = match grab.handle {
            CaretHandle::Start => content[..fixed.index].char_indices().next_back()?.0,
            _ => fixed.index + content[fixed.index..].chars().next()?.len_utf8(),
        };
        Some(fixed.at(index))
    }

    fn select(&self, anchor: Option<Caret>, focus: Option<Caret>) {
        if let Some(region) = self.0.value().region.try_get() {
            region.keep_row(anchor.is_some() && anchor != focus);
        }
        *self.0.value().anchor.borrow_mut() = anchor;
        *self.0.value().focus.borrow_mut() = focus;
        self.paint();
    }

    /// Moves an end in a row of `list` that went to the nearest row that stayed, in the order
    /// the keys were in (`previous`): after it for an end that starts the selection, else
    /// before it, and the other way when there is none that way.
    fn clamp(&self, list: NodeId, previous: &[RowKey]) {
        let Some(rows) = rows_of(list) else {
            return;
        };
        let (Some(anchor), Some(focus)) = (self.anchor(), self.focus()) else {
            return;
        };
        let items = self.items();
        let item_of = |caret: &Caret| {
            items.iter().position(|item| match (item, &caret.spot) {
                (SelectionItem::Text(text), Spot::Text(held)) => text == held,
                (SelectionItem::Rows(held, _), Spot::Row { list, .. }) => held == list,
                _ => false,
            })
        };
        let was = |caret: &Caret| match &caret.spot {
            Spot::Row {
                list: held,
                key,
                part,
            } if *held == list => Some((
                previous.iter().position(|shown| shown == key)?,
                *part,
                caret.index,
            )),
            _ => None,
        };
        let starts = |caret: &Caret, other: &Caret| match (item_of(caret), item_of(other)) {
            (Some(left), Some(right)) if left != right => left < right,
            _ => match (was(caret), was(other)) {
                (Some(left), Some(right)) => left <= right,
                _ => true,
            },
        };
        let moved = |caret: &Caret, other: &Caret| -> Option<Option<Caret>> {
            let Spot::Row {
                list: held, key, ..
            } = &caret.spot
            else {
                return None;
            };
            if *held != list || rows.index_of(key).is_some() {
                return None;
            }
            Some(
                replacement(&*rows, previous, key, starts(caret, other)).map(|(key, after)| {
                    match after {
                        true => Caret::row(list, key, 0, 0),
                        false => Caret::row(list, key, END, END),
                    }
                }),
            )
        };
        let (moved_anchor, moved_focus) = (moved(&anchor, &focus), moved(&focus, &anchor));
        if moved_anchor.is_none() && moved_focus.is_none() {
            self.paint();
            return;
        }
        match (
            moved_anchor.unwrap_or(Some(anchor)),
            moved_focus.unwrap_or(Some(focus)),
        ) {
            (Some(anchor), Some(focus)) => self.select(Some(anchor), Some(focus)),
            _ => self.select(None, None),
        }
    }

    pub(super) fn select_all(&self) {
        let items = self.items();
        let first = items.iter().find_map(|item| match item {
            SelectionItem::Text(text) => Some(Caret::text(*text, 0)),
            SelectionItem::Rows(list, rows) => Some(Caret::row(*list, rows.key_at(0)?, 0, 0)),
        });
        let last = items.iter().rev().find_map(|item| match item {
            SelectionItem::Text(text) => Some(Caret::text(*text, text.text().len())),
            SelectionItem::Rows(list, rows) => Some(Caret::row(
                *list,
                rows.key_at(rows.count().checked_sub(1)?)?,
                END,
                END,
            )),
        });
        if let (Some(first), Some(last)) = (first, last) {
            self.select(Some(first), Some(last));
        }
    }

    fn select_by_touch(&self, range: Option<(Caret, Caret)>) {
        let Some((start, end)) = range else {
            return;
        };
        self.0.value().touch.set(true);
        self.select(Some(start), Some(end));
    }

    pub(super) fn selected_text(&self) -> String {
        let items = self.items();
        let Some(ordered) = self.ordered(&items).filter(|(start, end, ..)| start != end) else {
            return String::new();
        };
        let (_, _, from, to) = &ordered;
        let mut copied = String::new();
        let mut above: Option<Option<NodeId>> = None;
        let mut join = |copied: &mut String, text: Option<NodeId>| {
            if let Some(above) = above {
                let beside = above
                    .zip(text)
                    .is_some_and(|(above, text)| on_one_line(above, text));
                copied.push(match beside {
                    true => ' ',
                    false => '\n',
                });
            }
            above = Some(text);
        };
        for (at, item) in items.iter().enumerate() {
            if at < from.0 || at > to.0 {
                continue;
            }
            match item {
                SelectionItem::Text(text) => {
                    let range = Self::text_range(*text, &ordered);
                    if range.is_empty() {
                        continue;
                    }
                    join(&mut copied, Some(*text));
                    copied.push_str(slice(&text.text(), range.start, range.end));
                }
                SelectionItem::Rows(_, rows) => {
                    let Some(coverage) = Self::coverage(at, Some(&ordered)) else {
                        continue;
                    };
                    let count = rows.count();
                    let shown: HashMap<usize, NodeId> = rows
                        .shown()
                        .into_iter()
                        .filter_map(|(key, row)| Some((rows.index_of(&key)?, row)))
                        .collect();
                    let first = if at == from.0 { from.1 } else { 0 };
                    let last = if at == to.0 { to.1 } else { END };
                    for row in first..=last.min(count.saturating_sub(1)) {
                        if row >= count {
                            break;
                        }
                        join(&mut copied, None);
                        match shown.get(&row) {
                            Some(node) => {
                                let parts: Vec<String> = texts_under(*node)
                                    .into_iter()
                                    .enumerate()
                                    .filter_map(|(part, text)| {
                                        let range =
                                            Self::row_range(rows.as_ref(), &coverage, row, part)?;
                                        Some(slice(&text.text(), range.start, range.end).to_owned())
                                    })
                                    .collect();
                                copied.push_str(&parts.join("\n"));
                            }
                            None => {
                                let content = rows
                                    .key_at(row)
                                    .and_then(|key| rows.text(&key))
                                    .unwrap_or_default();
                                let range = Self::unbuilt_range(rows.as_ref(), &coverage, row);
                                copied.push_str(slice(&content, range.start, range.end));
                            }
                        }
                    }
                }
            }
        }
        copied
    }
}

fn on_one_line(above: NodeId, text: NodeId) -> bool {
    match (window_rect(above), window_rect(text)) {
        (Some(above), Some(rect)) => rect.top() < above.bottom() - 1.0,
        _ => side_by_side(above, text),
    }
}

/// The row that takes the place of `key`, which went: the nearest one after it in `previous` that
/// stayed (`true`), or before it (`false`), looking `forward` first.
fn replacement(
    rows: &dyn SelectableRows,
    previous: &[RowKey],
    key: &RowKey,
    forward: bool,
) -> Option<(RowKey, bool)> {
    let at = previous.iter().position(|shown| shown == key)?;
    let stayed = |key: &&RowKey| rows.index_of(key).is_some();
    let after = || {
        previous[at + 1..]
            .iter()
            .find(stayed)
            .map(|key| (key.clone(), true))
    };
    let before = || {
        previous[..at]
            .iter()
            .rev()
            .find(stayed)
            .map(|key| (key.clone(), false))
    };
    match forward {
        true => after().or_else(before),
        false => before().or_else(after),
    }
}

fn floor(text: &str, index: usize) -> usize {
    let mut index = index.min(text.len());
    while !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn slice(text: &str, start: usize, end: usize) -> &str {
    let (start, end) = (floor(text, start), floor(text, end));
    text.get(start..end.max(start)).unwrap_or_default()
}

fn distance(rect: Rect, pos: Pos2) -> f32 {
    let x = (rect.left() - pos.x).max(pos.x - rect.right()).max(0.0);
    let y = (rect.top() - pos.y).max(pos.y - rect.bottom()).max(0.0);
    y * 1000.0 + x
}

fn key(
    state: State,
    copy_key: Option<Chord>,
    select_all_key: Option<Chord>,
    press: KeyPress,
) -> bool {
    if copy_key.is_some_and(|chord| chord.matches(press)) {
        return copy_selection(state);
    }
    if select_all_key.is_some_and(|chord| chord.matches(press)) {
        state.select_all();
        return true;
    }
    false
}

/// Whether anything was selected to copy.
pub(super) fn copy_selection(state: State) -> bool {
    let text = state.selected_text();
    if text.is_empty() {
        return false;
    }
    state.0.value().copies.get().copy(Clip::text(text));
    true
}

fn precedes(items: &[SelectionItem], left: &Caret, right: &Caret) -> bool {
    State::order(items, left) < State::order(items, right)
}

fn press(
    state: State,
    focusable: &NodeRef,
    on_toolbar: Callback<Option<Rect>>,
    drag_on: DragOn,
    press: PointerPress,
) {
    if press.touch {
        *state.0.value().grab.borrow_mut() = None;
        *state.0.value().origin.borrow_mut() = None;
        let again = press.clicks >= WORD_CLICKS;
        let handle = state.handle_at(press.pos);
        let Some((handle, moving)) = handle.filter(|_| !again || state.on_handle(press.pos)) else {
            // Selected as the finger lands, so its slip as it lifts takes nothing back.
            if again {
                let unit = Unit::clicked(press.clicks);
                let origin = state.unit_at(press.pos, unit);
                *state.0.value().origin.borrow_mut() = origin.clone();
                state.0.value().unit.set(unit);
                state.select_by_touch(origin);
                if state.on_text(press.pos) {
                    drag_on.landed(press.pos);
                }
            }
            return;
        };
        let items = state.items();
        let Some((start, end, ..)) = state.ordered(&items) else {
            return;
        };
        let fixed = match handle {
            CaretHandle::Start => end,
            _ => start,
        };
        let offset = state
            .caret_rect(&moving)
            .map_or(Vec2::ZERO, |caret| press.pos - caret.min);
        *state.0.value().grab.borrow_mut() = Some(Grab {
            fixed,
            offset,
            handle,
        });
        on_toolbar.call(None);
        return;
    }
    if let Some(target) = focusable.try_get() {
        target.focus();
    }
    state.0.value().touch.set(false);
    on_toolbar.call(None);
    if press.modifiers.shift {
        let caret = state.caret_at(press.pos);
        let anchor = state.anchor().or_else(|| caret.clone());
        state.0.value().unit.set(Unit::Character);
        *state.0.value().origin.borrow_mut() = anchor
            .as_ref()
            .map(|anchor| (anchor.clone(), anchor.clone()));
        state.select(anchor, caret);
        return;
    }
    let unit = Unit::clicked(press.clicks);
    let origin = state.unit_at(press.pos, unit);
    state.0.value().unit.set(unit);
    *state.0.value().origin.borrow_mut() = origin.clone();
    match origin {
        Some((start, end)) => state.select(Some(start), Some(end)),
        None => state.select(None, None),
    }
}

fn drag(state: State, autoscroll: Signal<bool>, drag_on: DragOn, press: PointerPress) {
    let grab = state.0.value().grab.borrow().clone();
    if let Some(grab) = grab {
        let caret = state.caret_at(press.pos - grab.offset);
        if let Some(caret) = caret.and_then(|caret| state.kept(&grab, caret)) {
            state.select(Some(grab.fixed), Some(caret));
        }
        return;
    }
    if press.touch && !drag_on.drags(press.pos) {
        return;
    }
    let pos = match state.0.value().region.try_get() {
        Some(region) => {
            let beyond = scroll_toward(region, press.pos, AUTOSCROLL_RATE);
            autoscroll.set(beyond.scrolled);
            beyond.inside
        }
        None => press.pos,
    };
    let origin = state.0.value().origin.borrow().clone();
    let (Some((start, end)), Some(reached)) =
        (origin, state.unit_at(pos, state.0.value().unit.get()))
    else {
        return;
    };
    let items = state.items();
    let (anchor, focus) = match precedes(&items, &reached.0, &start) {
        true => (end, reached.0),
        false => (start, reached.1),
    };
    state.select(Some(anchor), Some(focus));
}

fn show_toolbar(state: State, on_toolbar: Callback<Option<Rect>>) {
    on_toolbar.call(state.toolbar_rect());
}

fn tap(state: State, on_toolbar: Callback<Option<Rect>>, press: PointerPress) {
    if !press.touch {
        return;
    }
    let grabbed = state.0.value().grab.borrow_mut().take().is_some();
    if press.clicks >= WORD_CLICKS || (grabbed && state.on_handle(press.pos)) {
        show_toolbar(state, on_toolbar);
        return;
    }
    state.0.value().touch.set(false);
    state.select(None, None);
    on_toolbar.call(None);
}

fn long_press(state: State, on_toolbar: Callback<Option<Rect>>, press: PointerPress) {
    if !press.touch {
        return;
    }
    if !state.selected(press.pos) {
        state.select_by_touch(state.word_at(press.pos));
    }
    show_toolbar(state, on_toolbar);
}

/// The native body of `Selectable`.
#[component]
pub(super) fn NativeSelectable(
    children: Child,
    state: State,
    on_mark: Callback<SelectionMark>,
    copy_key: Prop<Option<Chord>>,
    select_all_key: Prop<Option<Chord>>,
    on_toolbar: Callback<Option<Rect>>,
) -> NodeId {
    state.0.value().region.fill(children);
    let focusable = NodeRef::new();
    let autoscroll = create_signal(false);
    let drag_on = DragOn::new();
    state.0.value().on_mark.set(on_mark);
    state.0.value().copies.set(Copies::here());
    state.paint();
    on_key(
        KeyAt::Node(focusable),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            event.press().is_some_and(|press| {
                key(
                    state,
                    copy_key.get_untracked(),
                    select_all_key.get_untracked(),
                    press,
                )
            })
        },
    );
    let press = crate::Press::new()
        .on_press(move |event: PointerPress| press(state, &focusable, on_toolbar, drag_on, event))
        .on_click_at(move |event: PointerPress| tap(state, on_toolbar, event))
        .on_secondary_press(move |event: PointerPress| {
            long_press(state, on_toolbar, event);
            false
        });
    let gesture = crate::Drag::new()
        .on_drag(move |event: PointerPress| drag(state, autoscroll, drag_on, event))
        .repeat(autoscroll)
        .press(press.on_pressed_change(move |active: bool| {
            if !active {
                autoscroll.set(false);
                drag_on.lifted();
                let inner = state.0.value();
                let selected = inner.origin.borrow_mut().take().is_some() && inner.touch.get();
                if inner.grab.borrow_mut().take().is_some() || selected {
                    show_toolbar(state, on_toolbar);
                }
            }
        }));
    view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer={gesture.on_pointer()}
            focusable=true
            @node_ref=&focusable
            tab_stop=false
            touch_target={Area::Text}
            takes={move || drag_on.claim(FingerClaim::after_hold().within(Area::CaretHandles))}
            claims={vec![Claim::always(Area::CaretHandles)]}
        >
            {children}
        </Interactive>
    }
}
