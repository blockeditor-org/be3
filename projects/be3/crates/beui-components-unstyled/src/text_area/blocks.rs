//! Widgets that stand in place of their line: the caret stops at one as at a letter, with its line
//! selected, and goes into the line's text only from there.

use beui_text_editor_core::{
    CursorLeftRightStop, EditorCommand, LRDirection, MoveMode, UDDirection, VerticalMoveMode,
};
use beui_view::reactive::*;
use beui_view::types::{Rect, Vec2};

use super::rows::{TextWidget, block_in};
use super::state::LineSelection;
use super::{Context, Surface, TextAreaState};

/// The widget that stands in place of `line`.
fn block_on(state: TextAreaState, widgets: &[TextWidget], line: usize) -> Option<usize> {
    state.with_snapshot(|snapshot| {
        if !snapshot.loaded || snapshot.highlight.is_none() {
            return None;
        }
        let range = snapshot.lines.range(line);
        let look = snapshot.highlight().line_look(range.start);
        block_in(widgets, range.start..range.end, &look)
    })
}

/// The widget standing in place of the line that alone is selected.
pub(super) fn selected_block(state: TextAreaState, widgets: &[TextWidget]) -> Option<usize> {
    let selected = state.selection_ranges().into_iter().next()?;
    let alone = state.line_selection(selected.start) == Some(LineSelection::Alone);
    let line = state.with_snapshot(|snapshot| snapshot.lines.line_of(selected.start));
    alone.then(|| block_on(state, widgets, line)).flatten()
}

impl Surface {
    pub(super) fn block_on(&self, line: usize) -> Option<usize> {
        self.block?;
        (self.widgets).with_untracked(|widgets| block_on(self.state, widgets, line))
    }

    pub(super) fn selected_block(&self) -> Option<usize> {
        self.block?;
        (self.widgets).with_untracked(|widgets| selected_block(self.state, widgets))
    }

    /// The lines a widget would stand in place of, but for the caret in them.
    pub(super) fn revealed(&self) -> Vec<usize> {
        let held = self.held.value();
        let rows = held.rows.borrow();
        let revealed = rows.iter().filter(|(_, entry)| {
            let model = entry.model;
            model.row.with_untracked(|row| row.block.is_some()) && !model.hidden.get_untracked()
        });
        revealed.map(|(line, _)| *line).collect()
    }

    /// Where the selected block is in the content's points, no taller than `room`, which shows its
    /// top.
    pub(super) fn selected_block_in_content(&self, room: f32) -> Option<Rect> {
        self.selected_block()?;
        let line = self.line_of(*self.state.caret_indices().first()?);
        let block = self.node_rect(&self.entry(line)?.block)?;
        let canvas = self.canvas_rect()?;
        let rect = block
            .translate(-canvas.min.to_vec2())
            .scaled(self.scale().recip());
        let height = rect.height().min(room.max(0.0));
        Some(Rect::from_min_size(
            rect.min,
            Vec2::new(rect.width(), height),
        ))
    }
}

/// Selects the block a finger is on, which is nothing to type in: no keyboard comes up for it.
pub(super) fn tap_block(cx: &Context, block: usize) {
    let start = (cx.widgets).with_untracked(|widgets| Some(widgets.get(block)?.range.start));
    let line = start.map(|start| cx.state.line_at(start).start);
    let at = line.map(|line| cx.state.with_core(|core| core.position(line)));
    cx.tapped.set(at);
    select_block(cx, block);
}

/// Whether the block a finger selected last still is.
pub(super) fn tapped_still(cx: &Context) -> bool {
    let Some(at) = cx.tapped.get() else {
        return false;
    };
    let widgets = cx.widgets.get();
    let Some(selected) = selected_block(cx.state, &widgets) else {
        return false;
    };
    let line = cx.state.line_at(widgets[selected].range.start).start;
    cx.state.with_core(|core| core.position_index(at)) == Some(line)
}

/// Selects the block the caret was put on, but for one whose line it was in: `open` ones stay so.
/// Answers whether it did.
pub(super) fn stop_at_block(cx: &Context, open: &[usize]) -> bool {
    let line = resting_line(cx).filter(|line| !open.contains(line));
    let Some(block) = line.and_then(|line| cx.block_on(line)) else {
        return false;
    };
    select_block(cx, block);
    true
}

/// Selects the line of a widget that stands in its place.
pub(super) fn select_block(cx: &Context, block: usize) {
    let range = (cx.widgets).with_untracked(|widgets| Some(widgets.get(block)?.range.clone()));
    let Some(range) = range else {
        return;
    };
    cx.focused.set(true);
    cx.state.select(cx.state.line_at(range.start));
    cx.state.set_selecting(false);
}

/// Extends the selection over the whole of the line of `block`, away from where it began.
pub(super) fn extend_over_block(cx: &Context, block: usize) {
    let range = (cx.widgets).with_untracked(|widgets| Some(widgets.get(block)?.range.clone()));
    let Some(range) = range else {
        return;
    };
    let line = cx.state.line_at(range.start);
    let (anchor, focus) = cx.state.with_core(|core| {
        let cursor = core.cursor_positions().first();
        let began = cursor.and_then(|cursor| core.position_index(cursor.pos.anchor));
        let began = began.unwrap_or(line.start);
        let (anchor, focus) = match began {
            _ if began <= line.start => (began, line.end),
            _ if began >= line.end => (began, line.start),
            _ => (line.start, line.end),
        };
        (core.position(anchor), core.position(focus))
    });
    cx.focused.set(true);
    cx.state
        .execute(EditorCommand::SetSelection { anchor, focus });
    cx.state.set_selecting(false);
}

/// Puts the selection's ends on the two of the block's line, its focus where a move `towards` goes
/// on from.
fn face(cx: &Context, line: usize, towards: UDDirection) {
    let range = cx
        .state
        .with_snapshot(|snapshot| snapshot.lines.range(line));
    let (anchor, focus) = match towards {
        UDDirection::Up => (range.end, range.start),
        UDDirection::Down => (range.start, range.end),
    };
    let (anchor, focus) = cx
        .state
        .with_core(|core| (core.position(anchor), core.position(focus)));
    cx.state
        .execute(EditorCommand::SelectOnTheWay { anchor, focus });
}

/// The line the one caret is on, or the one selection ends at.
fn focus_line(cx: &Context) -> Option<usize> {
    match cx.state.caret_indices()[..] {
        [focus] => Some(cx.line_of(focus)),
        _ => None,
    }
}

/// Turns the selection of a block the way a move goes on from it. One that `extends` it gives back
/// the newline it took first.
fn face_selected(cx: &Context, towards: UDDirection, extends: bool) {
    let Some(line) = selected_line(cx).filter(|_| cx.selected_block().is_some()) else {
        return;
    };
    let end = cx
        .state
        .with_snapshot(|snapshot| snapshot.lines.range(line).end);
    let ranges = cx.state.selection_ranges();
    if !extends || ranges.iter().all(|range| range.end == end) {
        face(cx, line, towards);
    }
}

/// Has a selection that a move `towards` brought into the line of a block take the line whole, or
/// give it back whole, but for the `open` ones.
fn take_whole(cx: &Context, open: &[usize], towards: UDDirection) {
    let line = focus_line(cx).filter(|line| !open.contains(line));
    let Some(line) = line.filter(|line| cx.block_on(*line).is_some()) else {
        return;
    };
    let range = cx
        .state
        .with_snapshot(|snapshot| snapshot.lines.range(line));
    let (anchor, focus) = cx.state.with_core(|core| {
        let anchor = core.cursor_positions()[0].pos.anchor;
        let far = match core.position_index(anchor) {
            // It began at this block, which stays selected.
            Some(began) if began == range.start => range.end,
            Some(began) if began == range.end => range.start,
            _ if towards == UDDirection::Up => range.start,
            _ => range.end,
        };
        (anchor, core.position(far))
    });
    cx.state
        .execute(EditorCommand::SelectOnTheWay { anchor, focus });
}

/// Moves the caret a row, which stops at a block and goes on past one it stands at. A selection takes
/// a block's line whole.
pub(super) fn move_by_row(cx: &Context, direction: UDDirection, mode: VerticalMoveMode) {
    let revealed = cx.revealed();
    // One in a text just opened stands where nobody put it.
    if mode == VerticalMoveMode::Move && stop_at_block(cx, &revealed) {
        return;
    }
    if mode != VerticalMoveMode::Duplicate {
        face_selected(cx, direction, mode == VerticalMoveMode::Select);
    }
    cx.state.move_by_row(direction, mode);
    match mode {
        VerticalMoveMode::Move => {}
        VerticalMoveMode::Select => return take_whole(cx, &revealed, direction),
        VerticalMoveMode::Duplicate => return,
    }
    let Some(line) = resting_line(cx).filter(|line| !revealed.contains(line)) else {
        return;
    };
    if cx.block_on(line).is_some() {
        face(cx, line, direction);
    }
}

/// The line that alone is selected, whose newline the selection may hold too.
fn selected_line(cx: &Context) -> Option<usize> {
    let selected = cx.state.selection_ranges().into_iter().next()?;
    Some(cx.line_of(selected.start))
}

/// The line the caret is on, with nothing selected.
fn resting_line(cx: &Context) -> Option<usize> {
    match &cx.state.selection_ranges()[..] {
        [caret] if caret.is_empty() => Some(cx.line_of(caret.start)),
        _ => None,
    }
}

/// Moves the caret along the text, which stops at a block and goes into the text of one it stands
/// at. A selection takes a block's line whole.
pub(super) fn move_across(
    cx: &Context,
    direction: LRDirection,
    stop: CursorLeftRightStop,
    mode: MoveMode,
) {
    let mut open = cx.revealed();
    if mode == MoveMode::Move && cx.selected_block().is_some() {
        open.extend(selected_line(cx));
    }
    let towards = match direction {
        LRDirection::Left => UDDirection::Up,
        LRDirection::Right => UDDirection::Down,
    };
    if mode == MoveMode::Select {
        face_selected(cx, towards, true);
    }
    cx.state.execute(EditorCommand::MoveCursorLeftRight {
        mode,
        direction,
        stop,
    });
    match mode {
        MoveMode::Move => {
            stop_at_block(cx, &open);
        }
        MoveMode::Select => take_whole(cx, &open, towards),
    }
}

/// Selects the block that deleting from the caret would join a line to, for the next to remove it.
pub(super) fn stops_deleting(cx: &Context, direction: LRDirection) -> bool {
    let Some(line) = resting_line(cx) else {
        return false;
    };
    let caret = cx.state.caret_indices()[0];
    let range = cx
        .state
        .with_snapshot(|snapshot| snapshot.lines.range(line));
    let own = !cx.revealed().contains(&line);
    let beside = match direction {
        _ if own && cx.block_on(line).is_some() => Some(line),
        LRDirection::Left if caret == range.start => line.checked_sub(1),
        LRDirection::Right if caret == range.end && range.newline => Some(line + 1),
        _ => None,
    };
    let Some(block) = beside.and_then(|line| cx.block_on(line)) else {
        return false;
    };
    select_block(cx, block);
    true
}
