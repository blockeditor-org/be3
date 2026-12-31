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
    fn block_on(&self, line: usize) -> Option<usize> {
        self.block?;
        (self.widgets).with_untracked(|widgets| block_on(self.state, widgets, line))
    }

    pub(super) fn selected_block(&self) -> Option<usize> {
        self.block?;
        (self.widgets).with_untracked(|widgets| selected_block(self.state, widgets))
    }

    /// The lines a widget would stand in place of, but for the caret in them.
    fn revealed(&self) -> Vec<usize> {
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

/// Moves the caret a row, which stops at a block and goes on past one it stands at.
pub(super) fn move_by_row(cx: &Context, direction: UDDirection, mode: VerticalMoveMode) {
    let revealed = cx.revealed();
    if mode == VerticalMoveMode::Move
        && cx.selected_block().is_some()
        && let Some(line) = selected_line(cx)
    {
        face(cx, line, direction);
    }
    cx.state.move_by_row(direction, mode);
    if mode != VerticalMoveMode::Move {
        return;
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
    cx.state.execute(EditorCommand::MoveCursorLeftRight {
        mode,
        direction,
        stop,
    });
    let line = match mode {
        MoveMode::Move => resting_line(cx),
        MoveMode::Select => focus_line(cx),
    };
    let Some(line) = line.filter(|line| !open.contains(line)) else {
        return;
    };
    let Some(block) = cx.block_on(line) else {
        return;
    };
    match mode {
        MoveMode::Move => select_block(cx, block),
        MoveMode::Select => {
            let range = cx
                .state
                .with_snapshot(|snapshot| snapshot.lines.range(line));
            let (anchor, focus) = cx.state.with_core(|core| {
                let anchor = core.cursor_positions()[0].pos.anchor;
                let far = match direction {
                    LRDirection::Left => range.start,
                    LRDirection::Right => range.end,
                };
                (anchor, core.position(far))
            });
            cx.state
                .execute(EditorCommand::SetSelection { anchor, focus });
        }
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
