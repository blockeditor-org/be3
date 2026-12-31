use std::ops::Range;

use be_lib_stable_hash::HashMap;
use beui_text_editor_core::Lines;
use beui_view::reactive::Selection;
use beui_view::types::{CaretHandle, Color};

use super::RemoteTextCursor;
use super::hooks::CaretKind;

/// What someone has selected of a line, its bytes counted from the line's start. What goes on past
/// the line ends at `usize::MAX`.
#[derive(Clone, PartialEq)]
pub(super) struct Selected {
    pub range: Range<usize>,
    pub by: By,
}

/// Whose a selection is, later ones shown over earlier: oneself, then the others in their order.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct By {
    place: usize,
    /// None for oneself.
    pub color: Option<Color>,
}

/// The cursors as one line shows them, their bytes counted from its start.
#[derive(Clone, PartialEq, Default)]
pub(super) struct LineCursors {
    pub selections: Vec<Selected>,
    pub carets: Vec<usize>,
    /// One of the carets is on the line with nothing selected.
    pub rests: bool,
    /// Where the input method's anchor stands: the first caret of all, if it is on the line.
    pub anchor: Option<usize>,
    /// The handles, and the carets of others and of what is dragged.
    pub others: Vec<(usize, CaretKind)>,
}

impl LineCursors {
    pub fn selects(&self, byte: usize) -> bool {
        let own = self.selections.iter();
        let mut own = own.filter(|selected| selected.by.color.is_none());
        own.any(|selected| selected.range.contains(&byte))
    }

    /// Whether a caret is in the line, `len` bytes long, or a selection holds a part of it: one that
    /// holds it whole, or ends at its edge, is not in it.
    pub fn within(&self, len: usize) -> bool {
        let own = self.selections.iter();
        let mut own = own.filter(|selected| selected.by.color.is_none());
        self.rests
            || own.any(|Selected { range, .. }| {
                let end = range.end.min(len);
                range.start < end && end - range.start < len
            })
    }
}

/// The cursors in a text by its lines, so what is typed on one line leaves those of the others as
/// they are.
#[derive(PartialEq, Default)]
pub(super) struct TextCursors {
    /// The lines a caret is on or a selection starts or ends on.
    ends: HashMap<usize, LineCursors>,
    /// The lines selected from end to end, by whom.
    whole: Vec<(Range<usize>, By)>,
}

/// What `TextCursors` are made from, in the document's bytes.
pub(super) struct Told {
    pub carets: Vec<usize>,
    pub selections: Vec<Range<usize>>,
    pub handles: Vec<(CaretHandle, usize)>,
    pub remote: Vec<RemoteTextCursor>,
    pub dropped: Option<usize>,
}

impl TextCursors {
    pub fn new(told: Told, lines: &Lines) -> Self {
        let mut cursors = Self::default();
        let place = |byte: usize| {
            let line = lines.line_of(byte);
            (line, byte - lines.start(line))
        };
        for (at, caret) in told.carets.into_iter().enumerate() {
            let (line, byte) = place(caret);
            let shown = cursors.ends.entry(line).or_default();
            shown.carets.push(byte);
            shown.anchor = shown.anchor.or((at == 0).then_some(byte));
        }
        let handles = told.handles.into_iter();
        let handles = handles.map(|(handle, byte)| (byte, CaretKind::Handle(handle)));
        let remote = told.remote.iter();
        let remote = remote.map(|remote| (remote.caret, CaretKind::Remote(remote.color)));
        let dropped = told.dropped.map(|byte| (byte, CaretKind::Drop));
        for (byte, kind) in handles.chain(remote).chain(dropped) {
            let (line, byte) = place(byte);
            cursors
                .ends
                .entry(line)
                .or_default()
                .others
                .push((byte, kind));
        }
        for range in told.selections.iter().filter(|range| range.is_empty()) {
            let (line, _) = place(range.start);
            cursors.ends.entry(line).or_default().rests = true;
        }
        let own = By {
            place: 0,
            color: None,
        };
        let own = told.selections.into_iter().map(|range| (range, own));
        let remote = (1..).zip(told.remote).map(|(place, remote)| {
            let color = Some(remote.color);
            (remote.selection, By { place, color })
        });
        for (range, by) in own
            .chain(remote)
            .filter(|(range, _)| range.start < range.end)
        {
            let (first, from) = place(range.start);
            let (last, to) = place(range.end);
            let mut select = |line: usize, range: Range<usize>| {
                let shown = cursors.ends.entry(line).or_default();
                shown.selections.push(Selected { range, by });
            };
            if first == last {
                select(first, from..to);
                continue;
            }
            select(first, from..usize::MAX);
            if to > 0 {
                select(last, 0..to);
            }
            if first + 1 < last {
                cursors.whole.push((first + 1..last, by));
            }
        }
        cursors
    }

    /// Those `line` shows.
    pub fn on(&self, line: usize) -> LineCursors {
        let mut shown = self.ends.get(&line).cloned().unwrap_or_default();
        let range = 0..usize::MAX;
        let whole = self.over(line).map(|by| Selected {
            range: range.clone(),
            by,
        });
        shown.selections.extend(whole);
        shown.selections.sort_by_key(|selected| selected.by.place);
        shown
    }

    fn over(&self, line: usize) -> impl Iterator<Item = By> {
        let whole = self.whole.iter();
        whole
            .filter(move |(lines, _)| lines.contains(&line))
            .map(|(_, by)| *by)
    }
}

impl Selection<usize> for TextCursors {
    fn holds(&self, line: &usize) -> bool {
        self.ends.contains_key(line) || self.over(*line).next().is_some()
    }

    fn differing(&self, other: &Self, mut changed: impl FnMut(&usize)) {
        for (line, shown) in &self.ends {
            if other.ends.get(line) != Some(shown) {
                changed(line);
            }
        }
        for line in other.ends.keys() {
            if !self.ends.contains_key(line) {
                changed(line);
            }
        }
        // Between two of these, every line is selected by the same.
        let mut edges: Vec<usize> = (self.whole.iter().chain(&other.whole))
            .flat_map(|(lines, _)| [lines.start, lines.end])
            .collect();
        edges.sort_unstable();
        edges.dedup();
        for edge in edges.windows(2) {
            if !self.over(edge[0]).eq(other.over(edge[0])) {
                (edge[0]..edge[1]).for_each(|line| changed(&line));
            }
        }
    }
}
