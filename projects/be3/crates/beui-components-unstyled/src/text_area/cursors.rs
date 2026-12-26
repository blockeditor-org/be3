use std::ops::Range;

use be_lib_stable_hash::HashMap;
use beui_view::reactive::Selection;
use beui_view::types::{CaretHandle, Color};

use super::RemoteTextCursor;
use super::hooks::CaretKind;
use super::rows::line_of;

/// The cursors as one line shows them, their bytes counted from its start. A selection that goes
/// on past the line ends at `usize::MAX`.
#[derive(Clone, PartialEq, Default)]
pub(super) struct LineCursors {
    /// What is selected, by another person in their colour.
    pub selections: Vec<(Range<usize>, Option<Color>)>,
    pub carets: Vec<usize>,
    /// Where the input method's anchor stands: the first caret of all, if it is on the line.
    pub anchor: Option<usize>,
    /// The handles, and the carets of others and of what is dragged.
    pub others: Vec<(usize, CaretKind)>,
}

impl LineCursors {
    pub fn selects(&self, byte: usize) -> bool {
        let mut own = self.selections.iter().filter(|(_, of)| of.is_none());
        own.any(|(range, _)| range.contains(&byte))
    }
}

/// The cursors in a text by its lines, so what is typed on one line leaves those of the others as
/// they are.
#[derive(PartialEq, Default)]
pub(super) struct TextCursors {
    /// The lines a caret is on or a selection starts or ends on.
    ends: HashMap<usize, LineCursors>,
    /// The lines selected from end to end, by whom.
    whole: Vec<(Range<usize>, Option<Color>)>,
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
    pub fn new(told: Told, starts: &[usize]) -> Self {
        let mut cursors = Self::default();
        let place = |byte: usize| {
            let line = line_of(starts, byte);
            (line, byte - starts.get(line).copied().unwrap_or(0))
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
        let own = told.selections.into_iter().map(|range| (range, None));
        let remote = told.remote.into_iter();
        let remote = remote.map(|remote| (remote.selection, Some(remote.color)));
        for (range, of) in own
            .chain(remote)
            .filter(|(range, _)| range.start < range.end)
        {
            let (first, from) = place(range.start);
            let (last, to) = place(range.end);
            let mut select = |line: usize, range: Range<usize>| {
                let shown = cursors.ends.entry(line).or_default();
                shown.selections.push((range, of));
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
                cursors.whole.push((first + 1..last, of));
            }
        }
        cursors
    }

    /// Those `line` shows.
    pub fn on(&self, line: usize) -> LineCursors {
        let mut shown = self.ends.get(&line).cloned().unwrap_or_default();
        let whole = self.over(line).map(|of| (0..usize::MAX, of));
        shown.selections.extend(whole);
        // Others' over one's own.
        shown.selections.sort_by_key(|(_, of)| of.is_some());
        shown
    }

    fn over(&self, line: usize) -> impl Iterator<Item = Option<Color>> {
        let whole = self.whole.iter();
        whole
            .filter(move |(lines, _)| lines.contains(&line))
            .map(|(_, of)| *of)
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
