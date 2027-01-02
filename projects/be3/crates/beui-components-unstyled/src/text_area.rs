use crate::actions::action_scope;
mod across;
mod actions;
mod blocks;
mod completion;
mod cursors;
pub mod emoji;
pub mod geometry;
pub mod hooks;
mod items;
pub mod keys;
mod lines;
pub mod rows;
pub mod state;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use accesskit::{Node, Role};

use beui_text_editor_core::{
    CursorHorizontalPositionMetric, CursorLeftRightStop, DragSelectionMode, EditorCommand, Fold,
    Folding, ImeCommand, LRDirection, Lines, MoveMode, Position, RowStep, TextLanguage,
    UDDirection, VerticalMoveMode, VisualRows,
};

use crate::scroll::{Scroll, ScrollApi, ScrollHandle, ScrollViewport};
use crate::secrets::Copies;
use beui_view::drag::Carry;
use beui_view::primitives::*;
use beui_view::reactive::ImeCursor;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::CaretHandle;
use beui_view::types::Color;
use beui_view::types::Dismiss;
use beui_view::types::FingerClaim;
use beui_view::types::FontId;
use beui_view::types::PickedFile;
use beui_view::types::ScrollPosition;
use beui_view::types::{Area, Claim, SoftKeyboard};
use beui_view::types::{TextLayout, TextRun};

use crate::drag_on::{DragOn, WORD_CLICKS};
use crate::text_menu::copied_lately;
use crate::{Carried, DragSource, Status};
use beui_view::types::input::MULTI_CLICK_DELAY;
use beui_view::types::{CursorIcon, ImeEvent, ImeText, Key, KeyPhase, KeyPress, PointerPress};
use beui_view::types::{Pos2, Rect, Vec2};
use beui_view::types::{handle_center, handle_reached, on_handle, toolbar_anchor};

use across::{Across, across};
use beui_text_editor_core::TextFragment;
pub(crate) use blocks::selected_block;
use blocks::{
    extend_over_block, select_block, stop_at_block, stops_deleting, tap_block, tapped_still,
};
use completion::{Completions, Query, query};
use cursors::{TextCursors, Told};
use lines::{AllLines, RowModel, SingleLine};
use rows::{BODY_SIZE, Composition, Inline, InlineItem, PlacedRow};
use state::{AreaGeometry, Grab, Reveal};

use beui_view::types::{Extent, InsetSides, Sides};
pub use completion::{Completion, CompletionMenu, CompletionRowHandle};
pub use emoji::search_emoji;
pub use geometry::{DocumentGeometry, TextAreaGeometry};
pub use hooks::{
    CaretKind, MarkerColumn, MarkerKind, PlainLine, QuoteBar, RowCaret, TextBlockHandle,
    TextBlockRoom, TextFold, TextGutterHandle, TextInlineHandle, TextInvisible, TextLeafHandle,
    TextLineHandle, TextMarkerHandle, TextRowHandle, TextSelection, TextWidgetHandle,
};
use hooks::{Margin, Margins};
pub use items::CheckColumn;
use items::{ItemCopy, Items, LandingLine, grab, items};
pub use lines::TextRuns;
pub use rows::{Lettering, Prose, RowTable, TextTone, TextWidget};
pub use state::LineSelection;
pub use state::{Cursors, ProseLine, ScrollAnchor, TextAreaLayout, TextAreaState, lay_out_prose};

/// How much shorter a view must get, in points, before the caret is kept in sight: less is
/// layout rounding, not a keyboard or a bar.
const SHRINK_TO_REVEAL: f32 = 1.0;
const REVEAL_MARGIN: Vec2 = Vec2::new(8.0, 3.0);
const REVEAL_ATTEMPTS: u8 = 3;
const SELECT_ALL_CLICKS: u32 = 4;
const LINE_CLICKS: u32 = 3;

/// How long the handle under a caret shows after a finger was last on it, as on Android.
const HANDLE_SHOWN: Duration = Duration::from_secs(4);
/// How long a text's scrolling has rested as its toolbar comes back.
const SCROLL_RESTS: Duration = Duration::from_millis(300);
const HANDLE_SLACK: f32 = 0.5;
/// How high a toolbar over a text may be, with the room between them.
const TOOLBAR_ROOM: f32 = 72.0;
/// How many digits of a line number the gutter has room for.
const GUTTER_DIGITS: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteTextCursor {
    pub selection: Range<usize>,
    pub caret: usize,
    pub color: Color,
}

/// How many characters of another person's selection a screen reader is read before the rest
/// is cut and only counted.
const EXCERPT_CHARS: usize = 24;

/// What a screen reader is told of the others editing a text: each one's selection by its
/// words, cut to an excerpt and counted when long, or the line its caret is on; none while no
/// one else is in it. A masked text says only that someone selects or edits it, since its words
/// and lines are what it hides.
fn others(
    bytes: &[u8],
    lines: &Lines,
    remote: &[RemoteTextCursor],
    masked: bool,
) -> Option<String> {
    let told: Vec<String> = remote
        .iter()
        .map(|cursor| {
            let within = |at: usize| at.min(bytes.len());
            let selection = within(cursor.selection.start)..within(cursor.selection.end);
            match (selection.is_empty(), masked) {
                (false, true) => "another person selects some of it".to_owned(),
                (true, true) => "another person is in it".to_owned(),
                (false, false) => {
                    let selected = String::from_utf8_lossy(&bytes[selection]);
                    let length = selected.chars().count();
                    match length > EXCERPT_CHARS {
                        false => format!("another person selects \u{201c}{selected}\u{201d}"),
                        true => {
                            let excerpt: String = selected.chars().take(EXCERPT_CHARS).collect();
                            format!(
                                "another person selects \u{201c}{excerpt}\u{2026}\u{201d} \
                                 ({length} characters)"
                            )
                        }
                    }
                }
                (true, false) => {
                    let caret = within(cursor.caret);
                    let line = lines.line_of(caret) + 1;
                    format!("another person's caret is on line {line}")
                }
            }
        })
        .collect();
    let told = told.join("; ");
    let mut chars = told.chars();
    let first = chars.next()?;
    Some(first.to_uppercase().chain(chars).collect())
}

type GeometryCell = Rc<Cell<Option<NodeId>>>;

#[derive(Clone)]
struct RowEntry {
    id: u64,
    row: NodeRef,
    geometry: GeometryCell,
    model: RowModel,
    block: NodeRef,
    fold: NodeRef,
}

impl RowEntry {
    fn row(&self) -> PlacedRow {
        untrack(|| self.model.placed())
    }

    fn rect(&self) -> Option<Rect> {
        self.row.try_get().and_then(window_rect)
    }

    fn text(&self) -> Option<TextGeometry> {
        measure_text(self.geometry.get()?).get_untracked()
    }

    fn text_rect(&self) -> Option<Rect> {
        let text = self.geometry.get()?;
        window_rect(text)
    }
}

struct Held {
    rows: RefCell<BTreeMap<usize, RowEntry>>,
    registered: Cell<u64>,
    reveal_attempts: Cell<u8>,
    row_cache: RefCell<lines::RowCache>,
}

#[derive(Clone, Copy)]
struct Surface {
    state: TextAreaState,
    single_line: bool,
    scroll_past_end: bool,
    held: Stored<Held>,
    visible: Memo<Vec<usize>>,
    /// How the text's lines fold, and which are folded.
    folding: ReadSignal<(Folding, Vec<Fold>)>,
    /// Every cursor in the text, of which a line hears of its own.
    cursors: Selector<usize, TextCursors>,
    widgets: Memo<Vec<TextWidget>>,
    geometry: Memo<TextAreaGeometry>,
    document: Memo<DocumentGeometry>,
    composition: ReadSignal<Option<Composition>>,
    placeholder: Memo<String>,
    font_size: Memo<f32>,
    prose: Memo<Option<Prose>>,
    metrics: Memo<(f32, u64)>,
    gutter: ReadSignal<f32>,
    /// The room a document's lines leave at their sides, the same for every row.
    margin: Margins,
    /// The room a code block leaves inside its background on each side, around its text: some
    /// where markers hang into the margin, none where its background stands just outside it.
    code_padding: ReadSignal<f32>,
    padding: ReadSignal<Sides>,
    scroll: ReadSignal<ScrollPosition>,
    /// What its text moves in, once built.
    scroller: ComponentRef<ScrollApi>,
    shift: Signal<f32>,
    view_width: Memo<f32>,
    view_height: Memo<f32>,
    focused: Signal<bool>,
    keyboard: ReadSignal<bool>,
    autoscroll: Signal<bool>,
    drag_on: DragOn,
    /// Where the last press went down.
    grabbed: StoredCell<Pos2>,
    /// What a press on a task's box carries its item by.
    grip: StoredCell<Option<Carried>>,
    /// What the text of a line lies on, over the block that stands in place of the line.
    over_block: Option<BuildFn<NodeId>>,
    /// What the copy of a carried item is drawn on.
    carried: Option<RenderFn<NodeId, NodeId>>,
    /// The item that is carried, in a text of many lines.
    items: Option<Items>,
    /// What the text was as a finger landed on it.
    landed: StoredCell<Landed>,
    /// Hides the caret's handle, a while after a finger was last on it.
    fade: Timer,
    /// Where the line of the block a finger selected last starts (`tapped_still`).
    tapped: Signal<Option<Position>>,
    /// Asks for the toolbar once what it waits for is over: another tap, or the text's scrolling.
    ask: Timer,
    viewport: NodeRef,
    /// How far from each edge of the view something covers it (the insets it took).
    covers: ReadSignal<Sides>,
    list: NodeRef,
    anchor: NodeId,
    masked: Memo<bool>,
    disabled: Memo<bool>,
    locked: Memo<bool>,
    remote_cursors: Memo<Vec<RemoteTextCursor>>,
    text_extent: Signal<Vec2>,
    block: Option<RenderFn<TextBlockHandle, NodeId>>,
    selected_widget: Option<RenderFn<usize, NodeId>>,
    text: RenderFn<TextRowHandle, NodeId>,
    line: RenderFn<TextLineHandle, NodeId>,
    gutter_face: Option<RenderFn<TextGutterHandle, NodeId>>,
    /// How far right each laid out row's text reaches, in the area's units, by row.
    extents: Signal<BTreeMap<u64, f32>>,
    on_content_size: Callback<Vec2>,
    completion: Memo<Option<Query>>,
    completions: Memo<Vec<Completion>>,
    completing: Memo<bool>,
    highlighted: Signal<usize>,
    dismissed: Signal<Option<usize>>,
    completion_layer: NodeRef,
    on_widget_open: Callback<usize>,
    on_submit: Callback<()>,
}

type Context = Surface;

#[derive(Clone, Copy)]
struct Parts {
    cx: Context,
    shown: Memo<String>,
}

impl AreaGeometry for Surface {
    fn caret_rect(&self, byte: usize) -> Option<Rect> {
        let canvas = self.canvas_rect()?;
        match self.caret_rect_at(byte) {
            Some(rect) => Some(
                rect.translate(-canvas.min.to_vec2())
                    .scaled(self.scale().recip()),
            ),
            None => {
                let y = self.estimated_y(byte)?;
                Some(Rect::from_min_size(
                    Pos2::new(self.padding.get_untracked().left, y),
                    Vec2::new(self.caret_width(), untrack(|| self.row_estimate())),
                ))
            }
        }
    }

    fn in_view(&self, byte: usize) -> Option<usize> {
        if Surface::in_view(self, byte) {
            return Some(byte);
        }
        let view = self.clear_rect()?;
        let first = self.hit(view.min + Vec2::splat(1.0))?;
        let row = self.caret_rect_at(first)?;
        match row.min.y >= view.min.y - 0.5 {
            true => Some(first),
            false => self.hit(Pos2::new(view.min.x + 1.0, row.max.y + 1.0)),
        }
    }

    fn index_at(&self, pos: Pos2) -> Option<usize> {
        self.hit(pos)
    }

    fn show_toolbar(&self) {
        Surface::show_toolbar(self);
    }
}

impl VisualRows for Surface {
    fn caret_x(&self, index: usize) -> Option<f32> {
        let canvas = self.canvas_rect()?;
        let line = self.line_of(index);
        // The text it stands in shows nowhere, but what stands in its place is where that starts.
        let hidden = self.entry(line)?.model.hidden.get_untracked();
        let index = match hidden {
            true => self.state.line_at(index).start,
            false => index,
        };
        let caret = self.caret_rect_at(index)?;
        Some((caret.min.x - canvas.min.x) / self.scale())
    }

    fn step(&self, index: usize, direction: UDDirection, x: f32) -> RowStep {
        self.row_step(index, direction, x)
            .unwrap_or(RowStep::Unknown)
    }
}

/// The selection made by touch, which has a handle at each end.
fn selection_handles(state: TextAreaState) -> Option<Range<usize>> {
    if !state.touch_mode().get_untracked() {
        return None;
    }
    let range = state.selection_ranges().into_iter().next()?;
    (range.start != range.end).then_some(range)
}

/// The caret set by touch, which has a handle under it.
fn caret_handle(state: TextAreaState, focused: Signal<bool>) -> Option<usize> {
    if !state.touch_mode().get_untracked()
        || !state.caret_handle().get_untracked()
        || !focused.get_untracked()
        || state
            .selection_ranges()
            .iter()
            .any(|range| !range.is_empty())
    {
        return None;
    }
    state.caret_indices().first().copied()
}

/// A block that is selected has none: its line is selected whole.
fn handles(
    state: TextAreaState,
    focused: Signal<bool>,
    widgets: &[TextWidget],
) -> Vec<(CaretHandle, usize)> {
    if selected_block(state, widgets).is_some() {
        return Vec::new();
    }
    match (caret_handle(state, focused), selection_handles(state)) {
        (Some(caret), _) => vec![(CaretHandle::Middle, caret)],
        (None, Some(range)) => vec![
            (CaretHandle::Start, range.start),
            (CaretHandle::End, range.end),
        ],
        (None, None) => Vec::new(),
    }
}

impl Surface {
    fn caret_width(&self) -> f32 {
        self.geometry.get_untracked().caret_width
    }

    fn scale(&self) -> f32 {
        lines::scale_of(&self.held)
    }

    fn canvas_rect(&self) -> Option<Rect> {
        self.state.canvas().try_get().and_then(window_rect)
    }

    fn node_rect(&self, node: &NodeRef) -> Option<Rect> {
        node.try_get().and_then(window_rect)
    }

    fn row_estimate(&self) -> f32 {
        let body = lay_out_text(
            &[TextRun::new("", FontId::proportional(self.font_size.get()))],
            TextLayout::DEFAULT,
            self.metrics.get().0,
        )
        .map_or(BODY_SIZE * 1.15, |line| line.size().y);
        let padding = self.line_padding();
        body + padding.0 + padding.1
    }

    /// The room above and below each row's text.
    fn line_padding(&self) -> (f32, f32) {
        match (self.single_line, self.prose.get()) {
            (true, _) => (0.0, 0.0),
            (false, Some(prose)) => prose.line_padding,
            (false, None) => self.document.get().line_padding,
        }
    }

    fn line_of(&self, byte: usize) -> usize {
        self.state
            .with_snapshot(|snapshot| snapshot.lines.line_of(byte))
    }

    fn entry(&self, line: usize) -> Option<RowEntry> {
        self.held.value().rows.borrow().get(&line).cloned()
    }

    fn caret_rect_at(&self, byte: usize) -> Option<Rect> {
        let entry = self.entry(self.line_of(byte))?;
        let display = entry.row().to_display(byte);
        entry.text()?.caret_rect(display, self.caret_width())
    }

    /// The row a caret at `index` steps to, from the rows its own line wraps into and
    /// the built rows of the visible lines around it. `None` when one of them is
    /// not laid out.
    fn row_step(&self, index: usize, direction: UDDirection, x: f32) -> Option<RowStep> {
        let line = self.line_of(index);
        let entry = self.entry(line)?;
        let hides = |entry: &RowEntry| entry.model.hidden.get_untracked();
        let text = entry.text()?;
        let rows = text.lines();
        let display = entry.row().to_display(index);
        let current = rows
            .partition_point(|row| row.bytes.start <= display)
            .saturating_sub(1);
        let within = match direction {
            UDDirection::Up => current.checked_sub(1),
            UDDirection::Down => Some(current + 1).filter(|next| *next < rows.len()),
        }
        .filter(|_| !hides(&entry));
        let (entry, text, rows, target) = match within {
            Some(target) => (entry, text, rows, target),
            None => {
                let visible = self.visible.get_untracked();
                let at = visible.binary_search(&line).ok()?;
                let next = match direction {
                    UDDirection::Up => at.checked_sub(1),
                    UDDirection::Down => Some(at + 1).filter(|next| *next < visible.len()),
                };
                let Some(next) = next else {
                    return Some(RowStep::Edge);
                };
                let entry = self.entry(visible[next])?;
                if hides(&entry) {
                    // What stands in its place is one row, which a selection takes whole.
                    let row = entry.row();
                    let bytes = row.start..row.start + row.row.len;
                    return Some(RowStep::Row {
                        nearest: match direction {
                            UDDirection::Up => bytes.start,
                            UDDirection::Down => bytes.end,
                        },
                        bytes,
                        wrapped_end: false,
                    });
                }
                let text = entry.text()?;
                let rows = text.lines();
                let target = match direction {
                    UDDirection::Up => rows.len().checked_sub(1)?,
                    UDDirection::Down => 0,
                };
                (entry, text, rows, target)
            }
        };
        let target_row = rows.get(target)?;
        let canvas = self.canvas_rect()?;
        let aim = Pos2::new(canvas.min.x + x * self.scale(), target_row.rect.center().y);
        let nearest = text.index_at(aim)?;
        let row = entry.row();
        Some(RowStep::Row {
            bytes: row.to_source(target_row.bytes.start)..row.to_source(target_row.bytes.end),
            nearest: row.to_source(nearest),
            wrapped_end: target + 1 < rows.len(),
        })
    }

    fn estimated_y(&self, byte: usize) -> Option<f32> {
        let line = self.line_of(byte);
        let list = self.list.try_get()?;
        let canvas = self.canvas_rect()?;
        let rect = window_rect(list)?;
        let offset = list.row_offset(&line)?;
        Some((rect.min.y - canvas.min.y) / self.scale() + offset)
    }

    /// The row whose text lies over the block in its place at `pos`, and over what follows that.
    fn over_block_at(&self, pos: Pos2) -> Option<RowEntry> {
        let held = self.held.value();
        let rows = held.rows.borrow();
        let over = |entry: &&RowEntry| {
            let text = entry.model.over.get_untracked().then(|| entry.text_rect());
            (text.flatten()).is_some_and(|text| (text.min.y..text.max.y).contains(&pos.y))
        };
        rows.values().find(over).cloned()
    }

    fn row_at(&self, pos: Pos2) -> Option<RowEntry> {
        if let Some(over) = self.over_block_at(pos) {
            return Some(over);
        }
        let held = self.held.value();
        let rows = held.rows.borrow();
        let placed: Vec<(Rect, &RowEntry)> = rows
            .values()
            .filter_map(|entry| Some((entry.rect()?, entry)))
            .collect();
        placed
            .iter()
            .find(|(rect, _)| pos.y < rect.max.y)
            .or(placed.last())
            .map(|(_, entry)| (*entry).clone())
    }

    fn shifted(&self, entry: &RowEntry, pos: Pos2) -> Pos2 {
        if !self.single_line {
            return pos;
        }
        let (Some(canvas), Some(laid)) = (self.canvas_rect(), entry.text_rect()) else {
            return pos;
        };
        let wanted = canvas.min.x
            + (self.padding.get_untracked().left - self.shift.get_untracked()) * self.scale();
        Pos2::new(pos.x + laid.min.x - wanted, pos.y)
    }

    fn below_end(&self, pos: Pos2) -> bool {
        if self.over_block_at(pos).is_some() {
            return false;
        }
        let held = self.held.value();
        let rows = held.rows.borrow();
        rows.values()
            .filter_map(|entry| entry.rect())
            .map(|rect| rect.max.y)
            .reduce(f32::max)
            .is_some_and(|bottom| pos.y > bottom)
    }

    /// The block that a press at `pos`, on no block, would put the caret in the hidden line of.
    fn block_beside(&self, pos: Pos2) -> Option<usize> {
        let target = match self.below_end(pos) {
            true => self.state.with_snapshot(|snapshot| snapshot.bytes.len()),
            false => self.hit(pos)?,
        };
        let line = self.line_of(target);
        let open = self.revealed().contains(&line);
        (!open).then(|| self.block_on(line)).flatten()
    }

    fn hit(&self, pos: Pos2) -> Option<usize> {
        let entry = self.row_at(pos)?;
        if entry.model.hidden.get_untracked() {
            let above = pos.y < entry.rect()?.center().y;
            let row = entry.row();
            return Some(match above {
                true => row.start,
                false => row.start + row.row.len,
            });
        }
        let text = entry.text()?;
        let display = text.index_at(self.shifted(&entry, pos))?;
        Some(entry.row().to_source(display))
    }

    /// Where the end of a selection a finger drags to `at` is put: past a line whose text is hidden,
    /// where its handle shows.
    fn past_hidden(&self, at: usize) -> usize {
        let hides = |entry: RowEntry| entry.model.hidden.get_untracked();
        if !self.entry(self.line_of(at)).is_some_and(hides) {
            return at;
        }
        let end = self.state.with_snapshot(|snapshot| snapshot.bytes.len());
        match at == self.state.line_at(at).start {
            true => at.saturating_sub(1),
            false => (at + 1).min(end),
        }
    }

    fn inline_at(&self, pos: Pos2) -> Option<(RowEntry, usize, InlineItem)> {
        let entry = self.row_at(pos)?;
        if entry.model.hidden.get_untracked() {
            return None;
        }
        let text = entry.text()?;
        let flow = text.inline_at(self.shifted(&entry, pos))?;
        let row = entry.row().row;
        let index = row.flow_item(flow)?;
        let item = row.inline.get(index)?.clone();
        Some((entry, index, item))
    }

    fn fold_at(&self, pos: Pos2) -> Option<usize> {
        let entry = self.row_at(pos)?;
        self.state.fold_of(entry.model.line.get_untracked())?;
        let arrow = self.node_rect(&entry.fold)?;
        arrow.contains(pos).then(|| entry.row().start)
    }

    fn block_at(&self, pos: Pos2) -> Option<usize> {
        if self.over_block_at(pos).is_some() {
            return None;
        }
        let held = self.held.value();
        let rows = held.rows.borrow();
        rows.values().find_map(|entry| {
            let index = entry.row().row.block?;
            let rect = self.node_rect(&entry.block)?;
            rect.contains(pos).then_some(index)
        })
    }

    fn reveal_caret(&self) {
        if self.single_line {
            if let Some(Reveal::Caret | Reveal::Kept) = self.state.take_reveal() {
                self.reveal_across();
            }
            return;
        }
        let position = self.scroll.get_untracked();
        if position.clear() <= 0.0 {
            return;
        }
        if let Some(anchor) = self.state.pending_scroll() {
            self.scroll_to_anchor(anchor);
            self.state.take_reveal();
            return;
        }
        // Each try takes what is asked: only one put back counts as another.
        let attempts = self.held.value().reveal_attempts.take();
        let Some(reveal) = self.state.take_reveal() else {
            return;
        };
        let place = match reveal {
            Reveal::Middle(position) => {
                let byte = self.state.shown_at(position);
                byte.and_then(|byte| self.in_content(byte))
            }
            Reveal::Caret | Reveal::Kept => {
                let room = position.clear() - 2.0 * REVEAL_MARGIN.y;
                let block = self.selected_block_in_content(room);
                block
                    .map(|rect| (rect, true))
                    .or_else(|| self.caret_in_content())
            }
        };
        let Some((rect, exact)) = place else {
            return;
        };
        let offset = match reveal {
            Reveal::Middle(_) => {
                let middle = rect.center().y - position.clear() / 2.0;
                middle.clamp(0.0, position.max_offset().max(0.0))
            }
            Reveal::Caret | Reveal::Kept => {
                let mut offset = position.clamped();
                if rect.min.y - REVEAL_MARGIN.y < offset {
                    offset = rect.min.y - REVEAL_MARGIN.y;
                }
                if rect.max.y + REVEAL_MARGIN.y > offset + position.clear() {
                    offset = rect.max.y + REVEAL_MARGIN.y - position.clear();
                }
                offset.clamp(0.0, position.max_offset().max(offset))
            }
        };
        if let Some(scroller) = self.scroller.try_get() {
            match reveal {
                Reveal::Caret | Reveal::Middle(_) if attempts == 0 => scroller.scroll_to(offset),
                // Another try only corrects where the first went.
                _ => scroller.put_at(offset),
            }
        }
        if !exact && attempts < REVEAL_ATTEMPTS {
            self.held.value().reveal_attempts.set(attempts + 1);
            match reveal {
                Reveal::Middle(position) => self.state.reveal(position),
                Reveal::Caret => self.state.reveal_cursor(),
                Reveal::Kept => self.state.keep_cursor(),
            }
        }
    }

    /// Puts `anchor`'s line at the top of the view. Until that line's row is built its place is
    /// estimated: the view moves there and the anchor stays pending, and the next change to the
    /// scroll or to the rows laid out tries again (rows laid out above it move it). It settles
    /// once the row is built and the view is already at it, or at once when the text is too
    /// short to scroll that far.
    fn scroll_to_anchor(&self, anchor: ScrollAnchor) {
        let Some(estimated) = self.estimated_y(anchor.line_start) else {
            return;
        };
        let exact = self
            .entry(self.line_of(anchor.line_start))
            .and_then(|entry| {
                let rect = entry.rect()?;
                let canvas = self.canvas_rect()?;
                Some((rect.min.y - canvas.min.y) / self.scale())
            });
        let target = (exact.unwrap_or(estimated) + anchor.within).max(0.0);
        let position = self.scroll.get_untracked();
        let most = position.max_offset().max(0.0);
        let offset = target.min(most);
        let there = (offset - position.clamped()).abs() <= 0.5;
        if !there && let Some(scroller) = self.scroller.try_get() {
            scroller.put_at(offset);
        }
        if (exact.is_some() && there) || target >= most {
            self.state.take_scroll_to();
            // At its line the view is where it was asked to be, so the anchor is reported as
            // asked: read back in the layout it settles in, it can name a row the list is about
            // to move. Only one cut short at the end of the text is read back.
            let reached = match target >= most {
                true => self.top_anchor(offset),
                false => Some(anchor),
            };
            if let Some(reached) = reached {
                self.state.set_scrolled(reached);
            }
        }
    }

    /// The line at the top of the view, and how far into it the view begins.
    fn top_anchor(&self, offset: f32) -> Option<ScrollAnchor> {
        let visible = self.visible.get_untracked();
        let list = self.list.try_get()?;
        let canvas = self.canvas_rect()?;
        let top = (window_rect(list)?.min.y - canvas.min.y) / self.scale();
        let line_y = |line: &usize| list.row_offset(line).map(|row| top + row);
        let below = visible.partition_point(|line| line_y(line).is_some_and(|y| y <= offset));
        let line = *visible.get(below.saturating_sub(1))?;
        Some(ScrollAnchor {
            line_start: self
                .state
                .with_snapshot(|snapshot| snapshot.lines.start(line)),
            within: offset - line_y(&line)?,
        })
    }

    /// The first caret's `in_content`.
    fn caret_in_content(&self) -> Option<(Rect, bool)> {
        self.in_content(self.state.caret_indices().first().copied()?)
    }

    /// A caret at `byte` in the content's points, from the top of the text, and whether that is
    /// where it was laid out rather than an estimate for a row not built yet.
    fn in_content(&self, byte: usize) -> Option<(Rect, bool)> {
        match (self.caret_rect_at(byte), self.canvas_rect()) {
            (Some(rect), Some(canvas)) => Some((
                rect.translate(-canvas.min.to_vec2())
                    .scaled(self.scale().recip()),
                true,
            )),
            _ => self.estimated_y(byte).map(|y| {
                (
                    Rect::from_min_size(
                        Pos2::new(0.0, y),
                        Vec2::new(0.0, untrack(|| self.row_estimate())),
                    ),
                    false,
                )
            }),
        }
    }

    /// What of the view nothing covers, in the window.
    fn clear_rect(&self) -> Option<Rect> {
        let scale = self.scale();
        let view = self.node_rect(&self.viewport)?.scaled(scale.recip());
        Some(self.covers.get_untracked().inside(view).scaled(scale))
    }

    /// The view got shorter by more than rounding (a keyboard or a bar came up under it) while focused: a caret that was in
    /// sight stays in sight. One already scrolled away is left there.
    fn keep_caret_in_sight(&self, position: ScrollPosition, was: f32) {
        if self.single_line
            || position.clear() >= was - SHRINK_TO_REVEAL
            || !self.focused.get_untracked()
        {
            return;
        }
        let Some((rect, _)) = self.caret_in_content() else {
            return;
        };
        // "Was in sight" is judged at the offset as it is now (already clamped to the shorter
        // view, so it can only have moved up) over the old view's height.
        let top = position.clamped();
        if rect.max.y >= top && rect.min.y <= top + was {
            self.state.keep_cursor();
        }
    }

    fn completion_key(&self, press: KeyPress) -> bool {
        if !self.completing.get_untracked() {
            return false;
        }
        let count = self.completions.get_untracked().len();
        let consumed = matches!(
            press.key,
            Key::ArrowDown | Key::ArrowUp | Key::Enter | Key::Tab | Key::Escape
        );
        if !consumed || !press.pressed || count == 0 {
            return consumed;
        }
        let highlighted = self.highlighted.get_untracked().min(count - 1);
        match press.key {
            Key::ArrowDown => self.highlighted.set((highlighted + 1) % count),
            Key::ArrowUp => self.highlighted.set((highlighted + count - 1) % count),
            Key::Enter | Key::Tab => self.complete(highlighted),
            _ => match self.completion_layer.try_get() {
                Some(layer) => {
                    crate::layer_stack::dismiss_layer(layer, Dismiss::Escape);
                }
                None => self.dismiss(),
            },
        }
        true
    }

    fn dismiss(&self) {
        let start = self
            .completion
            .get_untracked()
            .map(|query| query.range.start);
        self.dismissed.set(start);
    }

    fn complete(&self, index: usize) {
        let Some(query) = self.completion.get_untracked() else {
            return;
        };
        let Some(item) = self.completions.get_untracked().get(index).cloned() else {
            return;
        };
        let (anchor, focus) = self.state.with_core(|core| {
            (
                core.position(query.range.start),
                core.position(query.range.end),
            )
        });
        self.state
            .execute(EditorCommand::SetSelection { anchor, focus });
        self.state
            .execute(EditorCommand::InsertText(item.insert.as_bytes()));
        self.state.keep_cursor();
        self.state.focus();
    }

    fn caret_x(&self, byte: usize) -> Option<f32> {
        let entry = self.entry(self.line_of(byte))?;
        let text = entry.text()?;
        let caret = text.caret_rect(entry.row().to_display(byte), self.caret_width())?;
        Some((caret.min.x - entry.text_rect()?.min.x) / text.scale())
    }

    fn reveal_across(&self) {
        let Some(x) = self
            .state
            .caret_indices()
            .first()
            .and_then(|byte| self.caret_x(*byte))
        else {
            return;
        };
        let room = self.room();
        let mut shift = self.shift.get_untracked();
        if x < shift {
            shift = x;
        }
        if x > shift + room {
            shift = x - room;
        }
        self.shift_to(shift);
    }

    /// Scrolls a one-line field's text to `shift`, or as near as there is text.
    fn shift_to(&self, shift: f32) {
        self.shift.set(shift.clamp(0.0, self.most_shift()));
    }

    /// How far a one-line field's text scrolls: what of it does not fit.
    fn most_shift(&self) -> f32 {
        // Empty, it shows its placeholder, which stays where it is.
        match (self.state).with_snapshot(|snapshot| snapshot.bytes.is_empty()) {
            true => 0.0,
            false => (self.text_size().x - self.room()).max(0.0),
        }
    }

    fn text_size(&self) -> Vec2 {
        self.text_extent.get_untracked()
    }

    fn room(&self) -> f32 {
        let padding = self.padding.get_untracked();
        (self.view_width.get_untracked() - padding.left - padding.right - self.caret_width())
            .max(0.0)
    }

    fn handles(&self) -> Vec<(CaretHandle, usize)> {
        (self.widgets).with_untracked(|widgets| handles(self.state, self.focused, widgets))
    }

    fn shown_handles(&self) -> Vec<(CaretHandle, usize)> {
        self.handles()
            .into_iter()
            .filter(|(_, byte)| self.in_view(*byte))
            .collect()
    }

    fn in_view(&self, byte: usize) -> bool {
        let Some(caret) = self.caret_rect_at(byte) else {
            return false;
        };
        let Some(viewport) = self.clear_rect() else {
            return true;
        };
        match self.single_line {
            true => (viewport.min.x - HANDLE_SLACK..=viewport.max.x + HANDLE_SLACK)
                .contains(&caret.min.x),
            false => caret.max.y > viewport.min.y && caret.min.y < viewport.max.y,
        }
    }

    fn handle_at(&self, pos: Pos2) -> Option<CaretHandle> {
        self.shown_handles()
            .into_iter()
            .filter_map(|(handle, byte)| {
                let caret = self.caret_rect_at(byte)?;
                Some((handle, handle_reached(caret, handle, self.scale(), pos)?))
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .map(|(handle, _)| handle)
    }

    /// Where what the toolbar is over shows in the view.
    fn toolbar_rect(&self) -> Option<Rect> {
        let handles = selection_handles(self.state);
        let block = handles.is_some() && self.selected_block().is_some();
        let carets = match (self.caret(), handles) {
            (Some(caret), _) => self.caret_rect_at(caret)?,
            (None, Some(range)) if block => {
                self.node_rect(&self.entry(self.line_of(range.start))?.block)?
            }
            (None, Some(range)) => self
                .caret_in_window(range.start)?
                .union(self.caret_in_window(range.end)?),
            (None, None) => return None,
        };
        let view = self.clear_rect()?;
        let view = view.intersect(visible_rect(self.viewport.try_get()?)?);
        let mut shown = carets.intersect(view.expand(HANDLE_SLACK));
        // With no room above or below a block that fills the view, it lies over the top of that.
        let room = TOOLBAR_ROOM * self.scale();
        if block && shown.min.y < view.min.y + room && shown.max.y > view.max.y - room {
            shown.min.y = (view.min.y + room).min(shown.max.y);
        }
        shown
            .is_positive()
            .then(|| toolbar_anchor(shown, self.scale()))
    }

    /// The caret at `byte`, about where it would be if its line isn't built.
    fn caret_in_window(&self, byte: usize) -> Option<Rect> {
        let canvas = self.canvas_rect()?;
        let caret = self.caret_rect(byte)?;
        Some(caret.scaled(self.scale()).translate(canvas.min.to_vec2()))
    }

    fn show_toolbar(&self) {
        self.ask.stop();
        self.state.ask_toolbar(self.toolbar_rect());
    }

    fn hide_toolbar(&self) {
        self.ask.stop();
        self.state.hide_toolbar();
    }

    /// Shows the handle under the caret, for a while.
    fn show_caret_handle(&self) {
        self.state.set_caret_handle(true);
        self.fade.restart(HANDLE_SHOWN);
    }

    /// Where the caret is, with nothing selected.
    fn caret(&self) -> Option<usize> {
        let ranges = self.state.selection_ranges();
        let [range] = ranges.as_slice() else {
            return None;
        };
        range.is_empty().then_some(range.start)
    }

    /// Whether `pos` is on a letter, and not past a line's end or below them all.
    fn on_letters(&self, pos: Pos2) -> bool {
        let Some(target) = self.hit(pos) else {
            return false;
        };
        let ends = self.state.with_snapshot(|snapshot| {
            let line = snapshot.lines.line_of(target);
            snapshot.lines.range(line).end
        });
        // Marks that don't show may stand between what is hit and the end.
        let carets = self.caret_rect_at(target).zip(self.caret_rect_at(ends));
        let past = carets.is_none_or(|(hit, end)| {
            pos.x > end.max.x && (hit.center().y - end.center().y).abs() < end.height() / 2.0
        });
        !self.below_end(pos) && !past
    }

    fn on_handle(&self, pos: Pos2) -> bool {
        let scale = self.scale();
        self.shown_handles().into_iter().any(|(handle, byte)| {
            self.caret_rect_at(byte)
                .is_some_and(|caret| on_handle(caret, handle, scale, pos))
        })
    }

    fn inside(&self, pos: Pos2) -> (Pos2, Option<Beyond>) {
        let Some(rect) = self.clear_rect() else {
            return (pos, None);
        };
        let (along, start, end) = match self.single_line {
            true => (pos.x, rect.min.x, rect.max.x),
            false => (pos.y, rect.min.y, rect.max.y),
        };
        let end = (end - 1.0).max(start);
        let beyond = if along < start {
            Some(Beyond::Before)
        } else if along > end {
            Some(Beyond::After)
        } else {
            None
        };
        let along = along.clamp(start, end);
        let inside = match self.single_line {
            true => Pos2::new(along, pos.y),
            false => Pos2::new(pos.x, along),
        };
        (inside, beyond)
    }

    fn step_beyond(&self, beyond: Option<Beyond>, mode: MoveMode) {
        self.autoscroll.set(beyond.is_some());
        let Some(beyond) = beyond else {
            return;
        };
        if self.single_line {
            self.state.execute(EditorCommand::MoveCursorLeftRight {
                mode,
                direction: match beyond {
                    Beyond::Before => LRDirection::Left,
                    Beyond::After => LRDirection::Right,
                },
                stop: CursorLeftRightStop::UnicodeGraphemeCluster,
            });
            return;
        }
        self.state.move_by_row(
            match beyond {
                Beyond::Before => UDDirection::Up,
                Beyond::After => UDDirection::Down,
            },
            match mode {
                MoveMode::Select => VerticalMoveMode::Select,
                MoveMode::Move => VerticalMoveMode::Move,
            },
        );
    }
}

#[derive(Clone, Copy)]
enum Beyond {
    Before,
    After,
}

const ACCESSIBLE_TEXT_LIMIT: usize = 64 * 1024;

fn accessible_range(bytes: &[u8], caret: usize) -> Range<usize> {
    if bytes.len() <= ACCESSIBLE_TEXT_LIMIT {
        return 0..bytes.len();
    }
    let from = caret
        .min(bytes.len())
        .saturating_sub(ACCESSIBLE_TEXT_LIMIT / 2);
    let start = bytes[..from]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |newline| newline + 1);
    let to = (start + ACCESSIBLE_TEXT_LIMIT).min(bytes.len());
    let end = bytes[to..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(bytes.len(), |newline| to + newline);
    start..end
}

/// What a text was as a finger landed on it.
#[derive(Clone, Copy, Default)]
struct Landed {
    /// Where its caret was, of one with the focus and nothing selected.
    caret: Option<usize>,
    /// Whether its toolbar was open.
    toolbar: bool,
}

fn begin_handle_drag(cx: &Context, handle: CaretHandle, pos: Pos2) {
    let (grab, moving_byte) = match handle {
        CaretHandle::Middle => {
            let Some(caret) = caret_handle(cx.state, cx.focused) else {
                return;
            };
            (Grab::Caret, caret)
        }
        CaretHandle::Start | CaretHandle::End => {
            let Some(range) = selection_handles(cx.state) else {
                return;
            };
            let (fixed, moving) = match handle {
                CaretHandle::Start => (range.end, range.start),
                _ => (range.start, range.end),
            };
            (
                Grab::Selection {
                    fixed: cx.state.with_core(|core| core.position(fixed)),
                    handle,
                },
                moving,
            )
        }
    };
    let offset = cx
        .caret_rect_at(moving_byte)
        .map_or(Vec2::ZERO, |caret| pos - caret.min);
    cx.state.begin_grab(grab, offset);
}

fn drag_handle(cx: &Context, pos: Pos2) {
    let Some(grab) = cx.state.grab() else {
        return;
    };
    let offset = cx.state.grab_offset();
    let (inside, beyond) = cx.inside(pos - offset);
    let Some(target) = cx.hit(inside) else {
        return;
    };
    let target = match grab {
        Grab::Selection { .. } => cx.past_hidden(target),
        Grab::Caret => target,
    };
    let position = cx.state.with_core(|core| core.position(target));
    cx.hide_toolbar();
    let (anchor, mode) = match grab {
        Grab::Selection { fixed, .. } => (fixed, MoveMode::Select),
        Grab::Caret => (position, MoveMode::Move),
    };
    cx.state.execute(EditorCommand::SetSelection {
        anchor,
        focus: position,
    });
    cx.step_beyond(beyond, mode);
    if let Grab::Selection { fixed, handle } = grab {
        keep_a_letter(cx, fixed, handle);
    }
    cx.state.keep_cursor();
}

/// Keeps a selection dragged by `handle` a letter long: a handle does not cross the other end.
fn keep_a_letter(cx: &Context, fixed: Position, handle: CaretHandle) {
    let direction = match handle {
        CaretHandle::Start => LRDirection::Left,
        _ => LRDirection::Right,
    };
    let selected = cx.state.selection_ranges().into_iter().next();
    let kept = cx
        .state
        .with_core(|core| core.position_index(fixed))
        .zip(selected);
    let kept = kept.is_some_and(|(fixed, range)| {
        range.start < range.end
            && fixed
                == match direction {
                    LRDirection::Left => range.end,
                    LRDirection::Right => range.start,
                }
    });
    if kept {
        return;
    }
    cx.state.execute(EditorCommand::SetSelection {
        anchor: fixed,
        focus: fixed,
    });
    cx.state.execute(EditorCommand::MoveCursorLeftRight {
        mode: MoveMode::Select,
        direction,
        stop: CursorLeftRightStop::UnicodeGraphemeCluster,
    });
}

fn press(cx: &Context, press: PointerPress) {
    if cx.disabled.get_untracked() {
        return;
    }
    cx.grabbed.set(press.pos);
    let caret = cx.caret().filter(|_| cx.focused.get_untracked());
    cx.landed.set(Landed {
        caret,
        toolbar: untrack(|| cx.state.toolbar()).is_some(),
    });
    cx.ask.stop();
    cx.fade.stop();
    // A finger may yet scroll: a tap or a hold gives the text the focus.
    if !press.touch {
        cx.focused.set(true);
    }
    cx.state.set_touch_mode(press.touch);
    cx.state.end_grab();
    let block = cx.block_at(press.pos);
    if block.is_none() {
        cx.tapped.set(None);
    }
    if press.touch
        && let Some(handle) = cx.handle_at(press.pos)
        && (press.clicks < WORD_CLICKS || cx.on_handle(press.pos))
    {
        begin_handle_drag(cx, handle, press.pos);
        return;
    }
    if !press.touch {
        cx.state.set_caret_handle(false);
    }
    if let Some(block) = block {
        // A finger may yet scroll: its tap or long press selects the block.
        match press.touch {
            true => {}
            false if press.modifiers.shift => extend_over_block(cx, block),
            false => select_block(cx, block),
        }
        return;
    }
    if let Some(line_start) = cx.fold_at(press.pos) {
        let position = cx.state.with_core(|core| core.position(line_start));
        cx.state.execute(EditorCommand::ToggleCollapseAt(position));
        return;
    }
    if press.touch {
        // Selected as the finger lands, so its slip as it lifts takes nothing back; `release`
        // shows the toolbar.
        if press.clicks >= WORD_CLICKS {
            cx.hide_toolbar();
            cx.state.set_caret_handle(true);
            select_at(cx, press.pos, press.clicks, false, false);
            if cx.state.selecting() {
                cx.drag_on.landed(press.pos);
            }
        }
        return;
    }
    select_at(
        cx,
        press.pos,
        press.clicks,
        press.modifiers.shift,
        !cx.single_line && press.modifiers.alt != press.modifiers.ctrl,
    );
}

/// Selects the block a menu is asked for over, for the menu to be of it, but for one within what is
/// selected already. A finger's hold does so itself.
fn point_at_block(cx: &Context, press: PointerPress) {
    if press.touch || cx.disabled.get_untracked() {
        return;
    }
    let Some(block) = cx.block_at(press.pos) else {
        return;
    };
    let start = (cx.widgets).with_untracked(|widgets| widgets[block].range.start);
    if untrack(|| cx.state.line_selection(start)).is_none() {
        cx.hide_toolbar();
        select_block(cx, block);
    }
}

fn tap(cx: &Context, press: PointerPress) {
    if cx.disabled.get_untracked() {
        return;
    }
    let block = cx.block_at(press.pos);
    if let Some(block) = block
        && press.clicks == WORD_CLICKS
    {
        cx.hide_toolbar();
        cx.on_widget_open.call(block);
        return;
    }
    if !press.touch || cx.state.selecting() {
        return;
    }
    let landed = cx.landed.get();
    let grab = cx.state.end_grab();
    if grab.is_some() && cx.on_handle(press.pos) {
        cx.show_caret_handle();
        match matches!(grab, Some(Grab::Caret)) && landed.toolbar {
            true => cx.hide_toolbar(),
            false => cx.show_toolbar(),
        }
        return;
    }
    if let Some(block) = block {
        tap_block(cx, block);
        cx.show_toolbar();
        return;
    }
    if cx.hit(press.pos).is_none() {
        return;
    }
    if let Some(block) = cx.block_beside(press.pos) {
        tap_block(cx, block);
        cx.show_toolbar();
        return;
    }
    select_at(cx, press.pos, press.clicks, false, false);
    cx.state.set_selecting(false);
    cx.show_caret_handle();
    let again = landed.caret.is_some() && cx.caret() == landed.caret;
    match press.clicks >= WORD_CLICKS || (again && !landed.toolbar) {
        true => cx.show_toolbar(),
        false => {
            cx.hide_toolbar();
            if !again && !cx.locked.get_untracked() && copied_lately() {
                cx.state.ask_toolbar(None);
                cx.ask.start(Duration::from_secs_f32(MULTI_CLICK_DELAY));
            }
        }
    }
}

fn hold(cx: &Context, press: PointerPress) {
    if !press.touch || cx.disabled.get_untracked() || cx.state.grab().is_some() {
        return;
    }
    if let Some(block) = cx.block_at(press.pos) {
        tap_block(cx, block);
        cx.show_toolbar();
        return;
    }
    cx.focused.set(true);
    let inside = cx
        .hit(press.pos)
        .is_some_and(|target| cx.state.selection_contains(target));
    if inside {
        cx.show_toolbar();
        return;
    }
    cx.hide_toolbar();
    if !cx.on_letters(press.pos) {
        select_at(cx, press.pos, 1, false, false);
        cx.state.set_selecting(false);
        cx.show_caret_handle();
        cx.show_toolbar();
        return;
    }
    cx.state.set_caret_handle(true);
    select_at(cx, press.pos, WORD_CLICKS, false, false);
    // A word it selected grows by words as it drags on, and `release` shows the toolbar.
    match cx.state.selecting() {
        true => cx.drag_on.landed(press.pos),
        false => cx.show_toolbar(),
    }
}

fn select_at(cx: &Context, pos: Pos2, clicks: u32, extend: bool, syntax: bool) {
    if let Some((entry, index, item)) = cx.inline_at(pos) {
        match item.inline {
            Inline::Widget(index) => {
                let Some(widget) = cx.widgets.get_untracked().get(index).cloned() else {
                    return;
                };
                let (anchor, focus) = cx.state.with_core(|core| {
                    (
                        core.position(widget.range.start),
                        core.position(widget.range.end),
                    )
                });
                cx.state
                    .execute(EditorCommand::SetSelection { anchor, focus });
                cx.state.set_selecting(false);
                return;
            }
            Inline::Void => {
                let Some(range) = entry.row().inline_source(index) else {
                    return;
                };
                let (anchor, focus) = cx
                    .state
                    .with_core(|core| (core.position(range.start), core.position(range.end)));
                cx.state
                    .execute(EditorCommand::SetSelection { anchor, focus });
                cx.state.set_selecting(false);
                return;
            }
            Inline::Marker(_) | Inline::Quote => {}
        }
    }
    let Some(target) = cx.hit(pos) else {
        return;
    };
    if clicks >= SELECT_ALL_CLICKS {
        cx.state.execute(EditorCommand::SelectAll);
        cx.state.set_selecting(false);
        return;
    }
    if !extend && let Some(block) = cx.block_beside(pos) {
        select_block(cx, block);
        return;
    }
    let mode = match clicks {
        WORD_CLICKS => DragSelectionMode::select(CursorLeftRightStop::Word),
        LINE_CLICKS => DragSelectionMode::select(CursorLeftRightStop::Line),
        _ => DragSelectionMode::default(),
    };
    if clicks == 1 && !extend && cx.below_end(pos) {
        let end = cx.state.with_core(|core| core.position(usize::MAX));
        cx.state.execute(EditorCommand::SetSelection {
            anchor: end,
            focus: end,
        });
        cx.state.execute(EditorCommand::MoveCursorUpDown {
            direction: UDDirection::Down,
            mode: VerticalMoveMode::Move,
            metric: CursorHorizontalPositionMetric::Byte,
            stop: CursorLeftRightStop::UnicodeGraphemeCluster,
        });
        let Some(&caret) = cx.state.caret_indices().first() else {
            return;
        };
        let position = cx.state.with_core(|core| core.position(caret));
        cx.state.execute(EditorCommand::Click {
            position,
            mode,
            extend: false,
            select_syntax_node: syntax,
        });
        cx.state.set_selecting(true);
        cx.state.keep_cursor();
        return;
    }
    let position = cx.state.with_core(|core| core.position(target));
    cx.state.execute(EditorCommand::Click {
        position,
        mode,
        extend,
        select_syntax_node: syntax,
    });
    cx.state.set_selecting(true);
    cx.state.keep_cursor();
}

fn extend(cx: &Context, press: PointerPress) {
    if cx.disabled.get_untracked() {
        return;
    }
    if cx.state.grab().is_some() {
        drag_handle(cx, press.pos);
        return;
    }
    if !cx.state.selecting() || (press.touch && !cx.drag_on.drags(press.pos)) {
        return;
    }
    let (inside, beyond) = cx.inside(press.pos);
    let target = match cx.below_end(inside) {
        true => usize::MAX,
        false => {
            let Some(target) = cx.hit(inside) else {
                return;
            };
            match press.touch {
                true => cx.past_hidden(target),
                false => target,
            }
        }
    };
    let position = cx.state.with_core(|core| core.position(target));
    cx.state.execute(EditorCommand::Drag(position));
    cx.step_beyond(beyond, MoveMode::Select);
    cx.state.keep_cursor();
}

fn blur(cx: &Context) {
    cx.hide_toolbar();
    cx.state
        .execute(EditorCommand::Ime(ImeCommand::FinishComposing));
    cx.state.end_grab();
    cx.state.set_selecting(false);
    cx.state.set_caret_handle(false);
    cx.autoscroll.set(false);
    cx.state.end_undo_group();
}

fn release(cx: &Context, active: bool) {
    if active {
        return;
    }
    let touched = cx.state.selecting() && cx.state.touch_mode().get_untracked();
    let grab = cx.state.end_grab();
    if grab.is_some() || cx.state.caret_handle().get_untracked() {
        cx.show_caret_handle();
    }
    // A caret's toolbar comes back after its handle was dragged, and does not come by that.
    let asked = match grab {
        Some(Grab::Caret) => cx.landed.get().toolbar,
        Some(Grab::Selection { .. }) => true,
        None => touched,
    };
    if asked {
        cx.show_toolbar();
    } else if untrack(|| cx.state.toolbar_asked() && cx.state.toolbar().is_none()) {
        // The one a tap before asked for, which this press put off.
        cx.ask.start(Duration::from_secs_f32(MULTI_CLICK_DELAY));
    }
    cx.state.set_selecting(false);
    cx.drag_on.lifted();
    cx.autoscroll.set(false);
}

/// Has the toolbar away while the text scrolls or its field moves in the window, and where its
/// carets are after.
fn keep_toolbar_placed(cx: Context) {
    let state = cx.state;
    let scrolled = create_memo(move || {
        let scroll = cx.scroll.get();
        (scroll.offset, scroll.clear())
    });
    let asked = create_memo(move || state.toolbar_asked());
    let field = create_memo(move || match asked.get() {
        true => cx.viewport.try_get().and_then(follow_window_rect),
        false => None,
    });
    let was = StoredCell::new((scrolled.get_untracked(), None));
    create_effect(move || {
        let now = (scrolled.get(), field.get());
        let (scroll, stood) = was.replace(now);
        let moved = stood.is_some() && now.1.is_some() && now.1 != stood;
        untrack(|| {
            if (scroll != now.0 || moved) && state.toolbar_asked() {
                state.ask_toolbar(None);
                cx.ask.start(SCROLL_RESTS);
            }
        });
    });
    let content = state.content();
    create_effect(move || {
        content.track();
        // Once what changed is laid out, unless it waits for something already.
        if untrack(|| state.toolbar_asked()) && !cx.ask.running() {
            cx.ask.start(Duration::ZERO);
        }
    });
    on_cleanup(move || state.hide_toolbar());
}

/// A paste: an image to `on_image_paste`; text as a fragment, whose shape the
/// core places, and of which a single line takes the lines with something on them, joined by
/// spaces; `text/html` as the fragment the schema reads from it.
fn paste(cx: &Context, pasted: ClipItem, on_image_paste: Callback<PickedFile>) {
    if cx.locked.get_untracked() {
        return;
    }
    if pasted.format == formats::PNG {
        return on_image_paste.call(PickedFile {
            name: PASTED_IMAGE.to_owned(),
            data: pasted.data,
        });
    }
    let fragment = match pasted.format.as_str() {
        formats::HTML => cx
            .state
            .schema()
            .html()
            .map(|html| html.read_html(&String::from_utf8_lossy(&pasted.data))),
        _ => TextFragment::of(&pasted),
    };
    let Some(fragment) = fragment else {
        return;
    };
    if cx.single_line {
        let text = fragment.plain_text();
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        return insert_text(cx, &lines.join(" "));
    }
    cx.state.execute(EditorCommand::Paste(&fragment));
    typed(cx);
}

const PASTED_IMAGE: &str = "Pasted Image.png";

fn insert_text(cx: &Context, text: &str) {
    if cx.locked.get_untracked() {
        return;
    }
    let text = match cx.single_line {
        true => text.chars().filter(|letter| !letter.is_control()).collect(),
        false if text == "\n" || text == "\r" => String::new(),
        false => text.to_owned(),
    };
    if text.is_empty() {
        return;
    }
    cx.state.execute(EditorCommand::InsertText(text.as_bytes()));
    typed(cx);
}

/// The person typed or pasted something.
fn typed(cx: &Context) {
    copy_used();
    cx.state.set_caret_handle(false);
    cx.state.keep_cursor();
}

fn ime(cx: &Context, event: ImeEvent, key: impl Fn(KeyPress) -> bool) {
    if cx.locked.get_untracked() {
        return;
    }
    let letters = |text: &str| -> String {
        text.chars()
            .filter(|letter| !letter.is_control() || (!cx.single_line && *letter == '\t'))
            .collect()
    };
    let command = match &event {
        ImeEvent::Enabled => return,
        ImeEvent::Disabled | ImeEvent::FinishComposing => ImeCommand::FinishComposing,
        ImeEvent::SetComposingText(text) => {
            let text = letters(text);
            cx.state
                .execute(EditorCommand::Ime(ImeCommand::SetComposingText(&text)));
            typed(cx);
            return;
        }
        ImeEvent::CommitText(text) => {
            let mut lines = text.split('\n').peekable();
            while let Some(line) = lines.next() {
                let line = letters(line);
                cx.state
                    .execute(EditorCommand::Ime(ImeCommand::CommitText(&line)));
                if lines.peek().is_some() {
                    for pressed in [true, false] {
                        key(KeyPress {
                            key: Key::Enter,
                            pressed,
                            repeat: false,
                            modifiers: Default::default(),
                        });
                    }
                }
            }
            typed(cx);
            return;
        }
        ImeEvent::SetComposingRegion(range) => ImeCommand::SetComposingRegion(range.clone()),
        ImeEvent::ReplaceText { range, text } => {
            let text = letters(text);
            cx.state
                .execute(EditorCommand::Ime(ImeCommand::ReplaceText {
                    range: range.clone(),
                    text: &text,
                }));
            typed(cx);
            return;
        }
        // A phone's Backspace that is held says so again before it heard of what the first selected.
        ImeEvent::DeleteSurrounding {
            before: 1..,
            after: 0,
        } if cx.selected_block().is_some() => {
            cx.state.execute(EditorCommand::Delete {
                direction: LRDirection::Left,
                stop: CursorLeftRightStop::UnicodeGraphemeCluster,
            });
            typed(cx);
            return;
        }
        ImeEvent::DeleteSurrounding {
            before: 1..,
            after: 0,
        } if stops_deleting(cx, LRDirection::Left) => {
            cx.state.keep_cursor();
            return;
        }
        ImeEvent::DeleteSurrounding { before, after } => ImeCommand::DeleteSurrounding {
            before: *before,
            after: *after,
        },
        ImeEvent::SetSelection { anchor, focus } => {
            let open = cx.revealed();
            cx.state
                .execute(EditorCommand::Ime(ImeCommand::SetSelection {
                    anchor: *anchor,
                    focus: *focus,
                }));
            stop_at_block(cx, &open);
            cx.state.keep_cursor();
            return;
        }
    };
    cx.state.execute(EditorCommand::Ime(command));
    cx.state.keep_cursor();
}

fn field_key(cx: &Context, press: KeyPress) -> bool {
    // One that shows hears Escape itself.
    if press.pressed && press.key == Key::Escape {
        cx.hide_toolbar();
    }
    !cx.disabled.get_untracked()
        && !keys::leaves_on_tab(cx, press)
        && (cx.completion_key(press) || keys::key(cx, press))
}

/// The gutter's width, which holds `GUTTER_DIGITS` digits whatever the line count, so the text
/// does not move as lines are added; a longer number is cut to its last digits
/// (`lines::gutter_number`).
fn gutter_width(font_size: f32, document: &DocumentGeometry, pixels_per_point: f32) -> f32 {
    let font = FontId::monospace(font_size);
    let digit = lay_out_text(
        &[TextRun::new("0", font)],
        TextLayout::DEFAULT,
        pixels_per_point,
    )
    .map_or(font_size * 0.6, |line| line.size().x);
    document.gutter + digit * GUTTER_DIGITS as f32
}

#[derive(Clone, Copy)]
struct Field {
    cx: Context,
    described: Memo<Node>,
    frame: Stored<RefCell<Option<Render<NodeId, NodeId>>>>,
    inner: NodeRef,
    size: Signal<Vec2>,
    cursor: Memo<CursorIcon>,
    hover_cursor: Signal<CursorIcon>,
    autoscroll: ReadSignal<bool>,
    tab_stop: Memo<bool>,
    keyboard_on_focus: bool,
    ime_cursor: Memo<Option<ImeCursor>>,
    ime_text: Memo<Option<ImeText>>,
    on_focus_change: Callback<bool>,
    on_hover_change: Callback<bool>,
    on_image_paste: Callback<PickedFile>,
}

/// What a [`TextArea`]'s `scroll` builds: a `Scroll` around `content` that fills `api`, which
/// the text moves it by, and tells `on_change` where it is. Nothing that scrolls shows where the `gutter` ends, so its edge is
/// drawn here.
pub struct TextAreaScrollHandle {
    pub gutter: ReadSignal<f32>,
    pub api: ComponentRef<ScrollApi>,
    pub on_change: Callback<ScrollPosition>,
    pub content: NodeId,
}

/// Beyond the usual editing keys: Ctrl or Alt with Left/Right and
/// Backspace/Delete go by a word; Alt+Up/Down grow and shrink the selection by
/// syntax node; Alt+Shift+Up/Down move the lines, or an item of a list with all
/// under it; Ctrl+Alt+Up/Down add a cursor above or below; Ctrl+Enter and
/// Ctrl+Shift+Enter insert a line below or above; Ctrl+Shift+Z and Ctrl+Y redo.
/// Tab and Shift+Tab indent and outdent; Escape then Tab or Shift+Tab moves the
/// focus out instead. Find (Ctrl+F), Find and replace (Ctrl+H), the next and
/// previous match (Ctrl+G, Ctrl+Shift+G), Duplicate the line (Ctrl+Shift+D),
/// Select the next occurrence (Ctrl+D) and folding (Ctrl+Shift+[) are actions
/// that answer while the focus is in it or in its find bar; Escape closes Find. Ctrl with a letter
/// runs the schema tool with that shortcut on the selected node.
///
/// Single-line (as `TextInput`), Up/Down move to the start and end, Enter calls
/// `on_submit` or, without one, is left to what is around it (a dialog's
/// confirm), and Tab, Escape, Alt+Up/Down and the Ctrl chords above are left
/// alone. Space always inserts text.
///
/// `line_numbers` shows the gutter of line numbers (and folding arrows) for a document that is
/// not rich text, with a `gutter` face; it holds four digits whatever the line count. `scroll_past_end` leaves room
/// below the last line to scroll it up to the top of the view, as an editor that fills its
/// place does; an area whose height follows its text must not, or it would grow with the room.
#[component]
pub fn TextArea(
    #[prop(default = ComponentRef::new())] api: ComponentRef<TextAreaApi>,
    state: TextAreaState,
    #[prop(default = false)] single_line: bool,
    #[prop(default = true)] line_numbers: Prop<bool>,
    #[prop(default = false)] scroll_past_end: bool,
    #[prop(default = Vec::new())] widgets: Prop<Vec<TextWidget>>,
    geometry: Prop<TextAreaGeometry>,
    #[prop(default = DocumentGeometry::default())] document: Prop<DocumentGeometry>,
    /// Draws each row's text.
    text: RenderFn<TextRowHandle, NodeId>,
    /// Draws a row's block around its text: a code block's background, a quote's bars, a rule.
    line: Option<RenderFn<TextLineHandle, NodeId>>,
    gutter: Option<RenderFn<TextGutterHandle, NodeId>>,
    #[prop(default = Vec::new())] remote_cursors: Prop<Vec<RemoteTextCursor>>,
    #[prop(default = None)] drop_caret: Prop<Option<usize>>,
    #[prop(default = String::new())] placeholder: Prop<String>,
    #[prop(default = false)] password: Prop<bool>,
    #[prop(default = false)] focused: Prop<bool>,
    #[prop(default = true)] keyboard_on_focus: bool,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] read_only: Prop<bool>,
    /// The find bar, shown above the text while `TextAreaState::find_open`, without which there
    /// is no finding.
    find: Option<Build<NodeId>>,
    #[prop(default = None)] prose: Prop<Option<Prose>>,
    /// The scroll its text moves in, else one that shows nothing of itself.
    scroll: Option<RenderFn<TextAreaScrollHandle, NodeId>>,
    /// What the text of a line lies on, over the block that stands in place of the line.
    over_block: Option<BuildFn<NodeId>>,
    /// The line that shows where a carried item of a list lands.
    landing: Option<BuildFn<NodeId>>,
    /// What the copy of one, which goes with the pointer, is drawn on.
    carried: Option<RenderFn<NodeId, NodeId>>,
    accessibility: Option<Prop<Node>>,
    frame: Option<Render<NodeId, NodeId>>,
    block: Option<RenderFn<TextBlockHandle, NodeId>>,
    selected_widget: Option<RenderFn<usize, NodeId>>,
    on_content_size: Callback<Vec2>,
    /// The menu of the emoji a `:name` typed into prose may mean, without which it stays as typed.
    emoji_menu: Option<CompletionMenu>,
    /// Hears the widget a line shows as a block opened: clicked twice, or Enter pressed while it is
    /// selected.
    on_widget_open: Callback<usize>,
    on_submit: Callback<()>,
    on_focus_change: Callback<bool>,
    on_hover_change: Callback<bool>,
    on_image_paste: Callback<PickedFile>,
) -> NodeId {
    let scroll = scroll.unwrap_or_else(|| {
        RenderFn::new(|scroll: TextAreaScrollHandle| {
            view! {
                <PlainScroll scroll />
            }
        })
    });
    let line = line.unwrap_or_else(|| {
        RenderFn::new(|line: TextLineHandle| {
            view! {
                <PlainLine line />
            }
        })
    });
    let gutter_face = gutter;
    let focus_request = focused;
    let completes = emoji_menu.is_some();
    let size = create_signal(Vec2::ZERO);
    let held = store(Held {
        rows: RefCell::new(BTreeMap::new()),
        registered: Cell::new(0),
        reveal_attempts: Cell::new(0),
        row_cache: RefCell::default(),
    });
    let scale = pixels_per_point();
    let fonts = use_font_changes();
    let scrolled = create_signal(ScrollPosition::ZERO);
    let scroller = ComponentRef::new();
    let shift = create_signal(0.0_f32);
    let focused = create_signal(false);
    let autoscroll = create_signal(false);
    let viewport = NodeRef::new();
    let covers = create_signal(Sides::ZERO);
    let (outer, inner) = match single_line {
        true => (NodeRef::new(), viewport),
        false => (viewport, NodeRef::new()),
    };
    let masked = password.memo();
    takes_secret(masked);
    state.set_copies(Copies::here());
    let placeholder = placeholder.memo();
    let disabled = disabled.memo();
    let read_only = read_only.memo();
    let locked = create_memo(move || disabled.get() || read_only.get());
    let geometry = geometry.memo();
    let document = document.memo();
    let font_size = create_memo(move || geometry.get().font_size);
    let prose = prose.memo();
    let padding = create_memo(move || geometry.get().padding);
    let widgets = widgets.memo();
    let remote_cursors = remote_cursors.memo();
    let drop_caret = drop_caret.memo();
    let text_extent = create_signal(Vec2::ZERO);
    let view_width = create_memo(move || (size.get().x - covers.get().amount().x).max(0.0));

    let role = match single_line {
        true => Role::TextInput,
        false => Role::MultilineTextInput,
    };
    let accessibility = accessibility.unwrap_or_else(|| Prop::Static(Node::new(role)));
    let accessible = state.content();
    let moved = state.cursors();
    let described = create_memo(move || {
        accessible.track();
        let bytes = state.bytes();
        if bytes.len() > ACCESSIBLE_TEXT_LIMIT {
            moved.track();
        }
        let caret = state.caret_indices().first().copied().unwrap_or(0);
        let mut node = accessibility.get();
        let value = String::from_utf8_lossy(&bytes[accessible_range(&bytes, caret)]).into_owned();
        node.set_value(match masked.get() {
            true => rows::mask(&value),
            false => value,
        });
        let placeholder = placeholder.get();
        if !placeholder.is_empty() {
            node.set_placeholder(placeholder);
        }
        // Where the others editing it are: what each selects, or where each caret is.
        let masked = masked.get();
        let told = remote_cursors.with(|remote| {
            state.with_snapshot(|snapshot| others(&bytes, &snapshot.lines, remote, masked))
        });
        match told {
            Some(others) => node.set_description(others),
            None => node.clear_description(),
        }
        match disabled.get() {
            true => node.set_disabled(),
            false => node.clear_disabled(),
        }
        match read_only.get() && !disabled.get() {
            true => node.set_read_only(),
            false => node.clear_read_only(),
        }
        node
    });

    let content = state.content();
    // How many lines there are, and those of them folded away.
    let shown = create_memo(move || {
        content.track();
        state.with_snapshot(|snapshot| {
            let hidden: Vec<Range<usize>> = snapshot.folds.iter().map(Fold::hidden).collect();
            (snapshot.lines.count(), hidden)
        })
    });
    // Every row reads this and `composition`, and each letter asks for them anew.
    let folding = create_linked_signal(move || {
        content.track();
        state.with_snapshot(|snapshot| (snapshot.lines.folding(), snapshot.folds.clone()))
    });
    let visible = create_memo(move || {
        shown.with(|(count, hidden)| {
            (0..*count)
                .filter(|line| !hidden.iter().any(|lines| lines.contains(line)))
                .collect::<Vec<usize>>()
        })
    });
    let cursors = create_set_selector(move || {
        state.cursors().track();
        focused.track();
        state.touch_mode().track();
        state.caret_handle().track();
        let told = Told {
            carets: state.caret_indices(),
            selections: state.selection_ranges(),
            handles: widgets.with(|widgets| untrack(|| handles(state, focused, widgets))),
            remote: remote_cursors.get(),
            dropped: drop_caret.get(),
        };
        content.track();
        state.with_snapshot(|snapshot| TextCursors::new(told, &snapshot.lines))
    });
    let line_numbers = line_numbers.memo();
    let language = state.language();
    let gutter = create_memo(move || {
        let pixels_per_point = scale.get();
        fonts.track();
        let rich = language.get() == TextLanguage::RichText;
        match single_line || gutter_face.is_none() || !line_numbers.get() || rich {
            true => 0.0,
            false => gutter_width(font_size.get(), &document.get(), pixels_per_point),
        }
    });
    let gutter = create_linked_signal(move || gutter.get()).read_only();
    let margin = Margins::of(create_memo(move || {
        let writes = matches!(
            language.get(),
            TextLanguage::Markdown | TextLanguage::RichText
        );
        if !writes || prose.with(Option::is_some) || single_line {
            return Margin::default();
        }
        let size = font_size.get();
        let padding = padding.get();
        let width = view_width.get() - gutter.get() - padding.left - padding.right;
        // Beside the gutter, markers do not hang into a margin of their own: the gutter is the
        // room at the text's side.
        let document = document.get();
        Margin::centered(
            width,
            size,
            gutter.get() == 0.0 && view_width.get() >= size * document.margin_min_width_em,
            &document,
        )
    }));
    let code_padding = create_linked_signal(move || match margin.hangs.get() {
        true => font_size.get() * document.get().code_padding_em,
        false => 0.0,
    });
    let composition = create_linked_signal(move || {
        state.cursors().track();
        state.content().track();
        Some(Composition {
            range: state.composition()?,
        })
    });
    let completion = create_memo(move || {
        state.cursors().track();
        state.content().track();
        if !completes || !focused.get() || locked.get() || state.composition().is_some() {
            return None;
        }
        let prose = matches!(
            language.get(),
            TextLanguage::PlainText | TextLanguage::Markdown | TextLanguage::RichText
        );
        prose.then(|| query(state)).flatten()
    });
    let completions = create_memo(move || {
        let query = completion.get();
        query.map_or_else(Vec::new, |query| search_emoji(&query.text))
    });
    let dismissed = create_signal(None::<usize>);
    let completing = create_memo(move || {
        let Some(query) = completion.get() else {
            return false;
        };
        dismissed.get() != Some(query.range.start) && !completions.with(Vec::is_empty)
    });
    let highlighted = create_signal(0_usize);
    create_effect(move || match completion.get() {
        Some(_) => highlighted.set(0),
        None => dismissed.set(None),
    });
    let caret_width = create_memo(move || Extent::px(geometry.get().caret_width));
    let anchor = view! {
        <Frame width=caret_width />
    };

    let context = StoredCell::new(None::<Context>);
    let cx = Surface {
        state,
        single_line,
        scroll_past_end,
        held,
        visible,
        folding: folding.read_only(),
        cursors,
        widgets,
        geometry,
        document,
        composition: composition.read_only(),
        placeholder,
        font_size,
        prose,
        // The scale, and a count of the times it or the fonts changed: rows cached under other
        // metrics were laid out in other fonts.
        metrics: create_memo(move |previous: Option<&(f32, u64)>| {
            fonts.track();
            (scale.get(), previous.map_or(0, |(_, changes)| changes + 1))
        }),
        gutter,
        margin,
        code_padding: code_padding.read_only(),
        padding: create_linked_signal(move || padding.get()).read_only(),
        scroll: scrolled.read_only(),
        scroller,
        shift,
        view_width,
        view_height: create_memo(move || (size.get().y - covers.get().amount().y).max(0.0)),
        focused,
        keyboard: use_document_keyboard(),
        autoscroll,
        drag_on: DragOn::new(),
        tapped: create_signal(None),
        grabbed: StoredCell::new(Pos2::ZERO),
        grip: StoredCell::new(None),
        carried,
        over_block,
        items: (!single_line).then(|| items(state, context)),
        landed: StoredCell::new(Landed::default()),
        fade: create_timer(move || {
            state.set_caret_handle(false);
            None
        }),
        ask: create_timer(move || {
            if untrack(|| state.toolbar_asked()) {
                state.layout().get_untracked().show_toolbar();
            }
            None
        }),
        viewport,
        covers: covers.read_only(),
        list: NodeRef::new(),
        anchor,
        masked,
        disabled,
        locked,
        remote_cursors,
        text_extent,
        block,
        selected_widget,
        text,
        line,
        gutter_face,
        extents: create_signal(BTreeMap::new()),
        on_content_size,
        completion,
        completions,
        completing,
        highlighted,
        dismissed,
        completion_layer: NodeRef::new(),
        on_widget_open,
        on_submit,
    };
    state.publish_layout(TextAreaLayout::new(Rc::new(cx)));
    context.set(Some(cx));
    keep_toolbar_placed(cx);

    if single_line {
        let content = state.content();
        create_effect(move || {
            text_extent.track();
            view_width.track();
            content.track();
            untrack(|| cx.shift_to(shift.get()));
        });
    }

    let ime_cursor = create_memo(move || {
        state.cursors().track();
        if !focused.get() {
            return None;
        }
        Some(ImeCursor {
            node: anchor,
            rect: None,
        })
    });
    let ime_text = create_memo(move || {
        state.cursors().track();
        state.content().track();
        if !focused.get() {
            return None;
        }
        let surrounding = state.with_core(|core| core.ime_state())?;
        Some(ImeText {
            start: surrounding.start,
            text: surrounding.text,
            selection: surrounding.selection,
            composing: surrounding.composing,
        })
    });

    create_effect(move || {
        if state.take_focus_request() {
            focused.set(true);
        }
    });
    let requested = StoredCell::new(false);
    create_effect(move || {
        let wanted = focus_request.get();
        if requested.replace(wanted) || wanted {
            focused.set(wanted);
        }
    });
    let content = state.content();
    let shown = create_memo(move || {
        content.track();
        let value = String::from_utf8_lossy(&state.bytes()).into_owned();
        match (value.is_empty(), masked.get()) {
            (true, _) => placeholder.get(),
            (false, true) => rows::mask(&value),
            (false, false) => value,
        }
    });
    api.fill(TextAreaApi(Parts { cx, shown }));
    let revealing = create_timer(move || {
        cx.reveal_caret();
        None
    });
    let reveals = state.reveals();
    create_effect(move || {
        reveals.track();
        revealing.start(Duration::ZERO);
    });
    // `extents` changes as rows are laid out (each reports how far it reaches), so it stands for
    // "rows laid out": what moves a pending `scroll_to` on once its line's row is built. It
    // moves it on at once, in the layout that built the row, so the scroll settles in the frame
    // that started it rather than in later frames that ask for no time.
    let extents = cx.extents;
    create_effect(move || {
        let position = scrolled.get();
        extents.track();
        if single_line || position.clear() <= 0.0 {
            return;
        }
        untrack(|| match state.pending_scroll() {
            Some(anchor) => cx.scroll_to_anchor(anchor),
            None => {
                if let Some(anchor) = cx.top_anchor(position.clamped()) {
                    state.set_scrolled(anchor);
                }
            }
        });
    });
    create_effect_on(
        move || scrolled.get(),
        move |&position, was| {
            cx.keep_caret_in_sight(position, was.map_or(0.0, |was| was.clear()));
        },
    );
    let hover_cursor = create_signal(CursorIcon::Text);
    let cursor = create_memo(move || match disabled.get() {
        true => CursorIcon::Default,
        false => hover_cursor.get(),
    });
    let tab_stop = create_memo(move || !disabled.get());
    let field = Field {
        described,
        frame: store(RefCell::new(frame)),
        inner,
        size,
        cx,
        cursor,
        hover_cursor,
        autoscroll: autoscroll.read_only(),
        tab_stop,
        keyboard_on_focus,
        ime_cursor,
        ime_text,
        on_focus_change,
        on_hover_change,
        on_image_paste,
    };
    let width = create_memo(move || size.get().x);
    let height = create_memo(move || size.get().y);
    // The find bar and the text, which the same keys work in.
    let whole = NodeRef::new();
    if !single_line {
        action_scope(&whole);
        actions::register(state, locked, focused, find.is_some());
    }
    if find.is_some() {
        on_key(
            KeyAt::Node(whole),
            KeyPhase::Bubble,
            KeyReveal::Focus,
            move |event| {
                let closes = event
                    .press()
                    .is_some_and(|press| press.pressed && press.key == Key::Escape)
                    && state.find_open().get_untracked();
                if closes {
                    state.leave_find();
                }
                closes
            },
        );
    }

    let built = view! {
        <Frame
            @node_ref=&outer
            takes_insets={match single_line {
                true => InsetSides::NONE,
                false => InsetSides::ALL,
            }}
            on_insets={covers}
        >
            <List spacing=0.0>
                {match single_line {
                    true => view! {
                        <ListItem grow=1.0>
                            <Editing field={field} />
                        </ListItem>
                    },
                    false => view! {
                        <ListItem grow=1.0>
                            <Canvas width={width} height={height}>
                                <CanvasItem x=0.0 y=0.0 width={width} height={height}>
                                    <Frame padding={covers}>
                                        {scroll.call(TextAreaScrollHandle {
                                            gutter,
                                            api: scroller,
                                            on_change: Callback::new(move |at: ScrollPosition| scrolled.set(at)),
                                            content: view! {
                                                <Editing field={field} />
                                            },
                                        })}
                                    </Frame>
                                </CanvasItem>
                                {cx.items.zip(landing).map(|(items, face)| view! {
                                    <LandingLine items face />
                                })}
                            </Canvas>
                        </ListItem>
                    },
                }}
                {emoji_menu.map(|menu| view! {
                    <Show value={completing}>
                        <Completions cx menu />
                    </Show>
                })}
            </List>
        </Frame>
    };
    if single_line {
        return built;
    }
    report_size(built, size);
    create_effect(move || {
        if !focused.get() {
            state.say_no_more();
        }
    });
    view! {
        <List @node_ref=&whole spacing=0.0>
            {find.map(|bar| bar.call())}
            <ListItem grow=1.0>{built}</ListItem>
            <Show value={focused}>
                <Status said={state.said()} />
            </Show>
        </List>
    }
}

#[component]
fn PlainScroll(scroll: TextAreaScrollHandle) -> NodeId {
    let TextAreaScrollHandle {
        api,
        on_change,
        content,
        ..
    } = scroll;
    view! {
        <Scroll api on_change>|_: ScrollHandle|
            <ScrollViewport>{content}</ScrollViewport>
        </Scroll>
    }
}

#[component]
fn Editing(field: Field) -> NodeId {
    let Field {
        cx,
        described,
        frame,
        inner,
        size,
        cursor,
        hover_cursor: pointer_cursor,
        autoscroll,
        tab_stop,
        keyboard_on_focus,
        ime_cursor,
        ime_text,
        on_focus_change,
        on_hover_change,
        on_image_paste,
    } = field;
    let reads_html = cx.state.schema().html().is_some();
    // An image is offered only to a text area that takes one.
    let pastes_images = !on_image_paste.is_empty();
    let pastes = [formats::PNG]
        .into_iter()
        .filter(|_| pastes_images)
        .chain([formats::TEXT_FRAGMENT])
        .chain([formats::HTML].into_iter().filter(|_| reads_html))
        .chain([formats::TEXT])
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let focused = cx.focused;
    let typing_on = cx.state.typing_on();
    let held_back = create_memo(move || tapped_still(&cx));
    let field_node = NodeRef::new();
    beui_view::reactive::on_paste(field_node, pastes, move |pasted: ClipItem| {
        paste(&cx, pasted, on_image_paste)
    });
    component_accessibility(described);
    let single_line = cx.single_line;
    let disabled = cx.disabled;
    let locked = cx.locked;
    let Across { pointer, coast } = across(cx);
    let press = crate::Press::new()
        .on_press(move |event: PointerPress| {
            coast.stop();
            press(&cx, event);
        })
        .listening(pointer)
        .on_secondary_press(move |event: PointerPress| {
            point_at_block(&cx, event);
            // The menu around the text opens.
            false
        })
        .on_click_at(move |event: PointerPress| tap(&cx, event));
    let gesture = crate::Drag::new()
        .on_held(move |event: PointerPress| hold(&cx, event))
        .on_drag(move |event: PointerPress| extend(&cx, event))
        .repeat(autoscroll)
        .press(press.on_pressed_change(move |active: bool| release(&cx, active)));
    // A document's lists are carried by their markers.
    let carry = move |press: PointerPress| {
        let item = grab(cx, press)?;
        let (lifted, rect) = (item.lifted, item.rect);
        let copy = move || {
            view! {
                <ItemCopy cx lifted shown={item.shown.clone()} width={item.width} />
            }
        };
        Some(Carry::new(lifted).preview(copy).item(rect))
    };
    let carries = || {
        DragSource::new(carry)
            .lifts_on_long_press(true)
            .lifts_by_keys(false)
    };
    let source = (!single_line).then(|| carries().node(field_node).drag(gesture).build());
    let grip = (!single_line).then(|| carries().build());
    cx.grip.set(grip);
    let on_pointer = match source {
        Some(source) => source.on_pointer(),
        None => gesture.on_pointer(),
    };
    view! {
        <Interactive
            presses={gesture.presses()}
            on_pointer
            @node_ref=&field_node
            focusable=true
            focused
            tab_stop
            ime={move || !locked.get()}
            caret=true
            masked={cx.masked}
            keyboard={move || match () {
                _ if held_back.get() => SoftKeyboard::Held,
                _ if keyboard_on_focus || typing_on.get() => SoftKeyboard::OnFocus,
                _ => SoftKeyboard::OnPress,
            }}
            ime_cursor
            ime_text
            on_focus_change={move |is_focused: bool| {
                focused.set(is_focused);
                if !is_focused {
                    typing_on.set(false);
                    blur(&cx);
                }
                on_focus_change.call(is_focused);
            }}
            on_text={move |typed: String| insert_text(&cx, &typed)}
            on_ime={move |event: ImeEvent| {
                ime(&cx, event, |press| field_key(&cx, press))
            }}
            on_key={move |press: KeyPress| {
                cx.state.with_core(|core| core.composition()).is_some()
                    || field_key(&cx, press)
            }}
            cursor
            capture_presses={move || Area::when(!disabled.get())}
            takes={move || match cx.disabled.get() {
                true => FingerClaim::none(),
                false => cx.drag_on.claim(FingerClaim::after_hold()),
            }}
            claims={move || match cx.disabled.get() {
                true => Vec::new(),
                false => vec![Claim::always(Area::CaretHandles)],
            }}
            on_hover_change={on_hover_change}
            on_hover_move={move |event: PointerPress| {
                pointer_cursor.set(hover_cursor(&cx, event.pos));
            }}
        >
            {{
                match single_line {
                    false => {
                        let mut lines = view! {
                            <AllLines cx={cx} />
                        };
                        for carried in [source, grip].into_iter().flatten() {
                            lines = carried.face(lines);
                        }
                        lines
                    }
                    true => {
                        let field = view! {
                            <FieldFrame @node_ref=&inner size>
                                <SingleLine cx={cx} />
                            </FieldFrame>
                        };
                        match frame.value().borrow_mut().take() {
                            Some(frame) => frame.call(field),
                            None => field,
                        }
                    }
                }
            }}
        </Interactive>
    }
}

#[component]
fn FieldFrame(size: Signal<Vec2>, children: Child) -> NodeId {
    let built = view! {
        <Frame>{children}</Frame>
    };
    report_size(built, size);
    built
}

/// The area's own cursor. A task's box shows its own (`CheckColumn`).
fn hover_cursor(cx: &Context, pos: Pos2) -> CursorIcon {
    match () {
        _ if cx.block_at(pos).is_some() => CursorIcon::Default,
        _ if cx.fold_at(pos).is_some() => CursorIcon::PointingHand,
        _ if !cx.locked.get_untracked() && cx.marker_at(pos).is_some() => CursorIcon::Grab,
        _ => CursorIcon::Text,
    }
}

#[derive(Clone, Copy)]
pub struct TextAreaApi(Parts);

impl TextAreaApi {
    pub fn shown(&self) -> String {
        self.0.shown.get_untracked()
    }

    pub fn index_at(&self, pos: Pos2) -> usize {
        self.0.cx.hit(pos).unwrap_or(0)
    }

    pub fn remote_cursors(&self) -> Vec<RemoteTextCursor> {
        self.0.cx.remote_cursors.get_untracked()
    }

    pub fn state(&self) -> TextAreaState {
        self.0.cx.state
    }

    /// Where the handles in view are, each at the middle of what a finger takes.
    pub fn handles(&self) -> Vec<Pos2> {
        let cx = self.0.cx;
        cx.shown_handles()
            .into_iter()
            .filter_map(|(handle, byte)| {
                let center = handle_center(cx.caret_rect_at(byte)?, handle, cx.scale());
                Some(Pos2::new(center.x, center.y))
            })
            .collect()
    }
}
