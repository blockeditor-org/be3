//! Lines carried to another place in their text: an item of a list with all that is nested under
//! it, or the lines the cursors are in.

use std::ops::{Range, RangeInclusive};

use super::rich::{Worn, wear};
use super::{Core, Position, UndoClassification, markdown_list_marker, resolve_selection};
use crate::document::{DocumentView, TextIndentation};
use crate::schema::{LineLook, ListMarker};
use crate::{Fold, Lines, SyntaxHighlight, UDDirection};

/// An item of a list: its marker's line with everything beneath it that is part of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
    pub lines: Range<usize>,
    pub depth: usize,
}

/// A gap of a list an item can be put in: above `line`, at any of `depths`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListGap {
    pub line: usize,
    pub depths: RangeInclusive<usize>,
}

/// What a line is to the lists of its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Item(usize),
    /// A further line of the item at a depth.
    Held(usize),
    Blank,
    Other,
}

struct Outline<'a> {
    highlight: &'a SyntaxHighlight,
    lines: &'a Lines,
    bytes: &'a [u8],
    /// Whether the text writes its lists, as markdown does.
    written: bool,
    quote: usize,
}

impl Outline<'_> {
    fn look(&self, line: usize) -> LineLook {
        self.highlight.line_look(self.lines.start(line))
    }

    /// Where the quote's marks before `line` end.
    fn unquoted(&self, line: usize) -> usize {
        let range = self.lines.range(line);
        let mut at = range.start;
        for _ in 0..self.look(line).quote_marks {
            let mark = self.bytes[at..range.end]
                .iter()
                .position(|byte| *byte == b'>');
            let Some(mark) = mark else {
                break;
            };
            at += mark + 1;
            at += usize::from(self.bytes[at..range.end].first() == Some(&b' '));
        }
        at
    }

    /// The spaces and tabs `line` is indented by, past its quote's marks.
    fn indent(&self, line: usize) -> Range<usize> {
        let (from, end) = (self.unquoted(line), self.lines.range(line).end);
        let spaces = self.bytes[from..end]
            .iter()
            .take_while(|byte| matches!(byte, b' ' | b'\t'));
        from..from + spaces.count()
    }

    fn part(&self, line: usize) -> Part {
        if line >= self.lines.count() {
            return Part::Other;
        }
        let look = self.look(line);
        if self.written && self.indent(line).end == self.lines.range(line).end {
            return Part::Blank;
        }
        match look {
            LineLook { quote, .. } if quote != self.quote => Part::Other,
            LineLook {
                list: Some(_),
                depth,
                ..
            } => Part::Item(depth),
            LineLook {
                continues: true,
                depth,
                ..
            } => Part::Held(depth),
            LineLook {
                code_block: true,
                depth: depth @ 1..,
                ..
            } => Part::Held(depth - 1),
            _ => Part::Other,
        }
    }

    fn item(&self, line: usize) -> Option<ListItem> {
        let Part::Item(depth) = self.part(line) else {
            return None;
        };
        let mut end = line + 1;
        for next in line + 1..self.lines.count() {
            match self.part(next) {
                Part::Item(held) if held > depth => end = next + 1,
                Part::Held(held) if held >= depth => end = next + 1,
                Part::Blank => {}
                _ => break,
            }
        }
        Some(ListItem {
            lines: line..end,
            depth,
        })
    }

    /// The item whose lines `line` is one of, itself or by one nested in it.
    fn around(&self, line: usize) -> Option<ListItem> {
        let start = (0..=line).rev().find_map(|at| match self.part(at) {
            Part::Item(_) => Some(Some(at)),
            Part::Other => Some(None),
            _ => None,
        })??;
        self.item(start).filter(|item| item.lines.contains(&line))
    }

    /// The nearest item that starts above `line` in the same list.
    fn above(&self, line: usize, without: &Range<usize>) -> Option<(usize, usize)> {
        let mut lines = (0..line).rev().filter(|at| !without.contains(at));
        lines
            .find_map(|at| match self.part(at) {
                Part::Item(depth) => Some(Some((at, depth))),
                Part::Other => Some(None),
                _ => None,
            })
            .flatten()
    }

    /// The first item from `line` on with nothing but blank lines before it.
    fn below(&self, line: usize, without: &Range<usize>) -> Option<(usize, usize)> {
        let mut lines = (line..self.lines.count()).filter(|at| !without.contains(at));
        lines
            .find_map(|at| match self.part(at) {
                Part::Item(depth) => Some(Some((at, depth))),
                Part::Blank => None,
                _ => Some(None),
            })
            .flatten()
    }

    /// The lines of the list `line` is in, without the blank ones around it.
    fn list(&self, line: usize) -> Range<usize> {
        let inside = |at: &usize| self.part(*at) != Part::Other;
        let filled = |at: &usize| self.part(*at) != Part::Blank;
        let start = (0..=line).rev().take_while(inside).filter(filled).last();
        let end = (line..self.lines.count())
            .take_while(inside)
            .filter(filled)
            .last();
        start.unwrap_or(line)..end.unwrap_or(line) + 1
    }

    fn gap(&self, item: &ListItem, line: usize) -> Option<ListGap> {
        let without = &item.lines;
        let blank = |mut between: Range<usize>| between.all(|at| self.part(at) == Part::Blank);
        let own = line >= item.lines.start
            && (line <= item.lines.end || blank(item.lines.end..line.min(self.lines.count())));
        let line = match own {
            true => item.lines.start,
            false => line,
        };
        let above = self.above(line, without);
        let below = self.below(line, without);
        let mut under = (line..self.lines.count()).filter(|at| !without.contains(at));
        let under = under.find_map(|at| Some(self.part(at)).filter(|part| *part != Part::Blank));
        let ends = !matches!(under, Some(Part::Item(_) | Part::Held(_)));
        // Above an item, or right after the last line of a list.
        let edge = own
            || below.is_some_and(|(at, _)| at == line)
            || (ends && above.is_some() && !blank(line.checked_sub(1)?..line));
        if !edge {
            return None;
        }
        let depths = match (above, below) {
            (None, None) => item.depth..=item.depth,
            (None, Some((_, below))) => below..=below,
            (Some((_, above)), None) => 0..=above + 1,
            (Some((_, above)), Some((_, below))) => below..=below.max(above + 1),
        };
        let joins_above = self.written && above.is_none() && !own && self.reads_on(item, line);
        (!joins_above).then_some(ListGap { line, depths })
    }

    /// The items beside `item` in its list, as deep and under the same one.
    fn siblings(&self, item: &ListItem) -> Vec<usize> {
        let beside = |lines: &mut dyn Iterator<Item = usize>| {
            let mut found = Vec::new();
            for line in lines {
                match self.part(line) {
                    Part::Item(depth) if depth == item.depth => found.push(line),
                    Part::Item(depth) | Part::Held(depth) if depth >= item.depth => {}
                    Part::Held(depth) if depth + 1 == item.depth => {}
                    Part::Blank => {}
                    _ => break,
                }
            }
            found
        };
        let mut found = beside(&mut (0..item.lines.start).rev());
        found.extend(beside(&mut (item.lines.end..self.lines.count())));
        found
    }

    /// What an item put above `line` at `depth` is indented by.
    fn indent_at(
        &self,
        item: &ListItem,
        line: usize,
        depth: usize,
        indentation: TextIndentation,
    ) -> Vec<u8> {
        let written = |line: usize| self.bytes[self.indent(line)].to_vec();
        let below = self.below(line, &item.lines);
        if let Some((below, _)) = below.filter(|(_, held)| *held == depth) {
            return written(below);
        }
        let mut above = self.above(line, &item.lines);
        let Some((parent, held)) = above else {
            return written(item.lines.start);
        };
        if held < depth {
            let marker = markdown_list_marker(self.bytes, self.indent(parent).end);
            // What stands under an item starts no further left than its words.
            let words = marker.map_or(2, |marker| match marker.len {
                6 => 2,
                len => len,
            });
            let step = match indentation {
                TextIndentation::Tabs => 1,
                TextIndentation::Spaces { .. } => usize::from(indentation.width()).max(words),
            };
            return [written(parent), vec![indentation.byte(); step]].concat();
        }
        while let Some((at, held)) = above {
            if held <= depth {
                return written(at);
            }
            above = self.above(at, &item.lines);
        }
        Vec::new()
    }

    /// Whether markdown would read an `item` with nothing in it as more of the paragraph right
    /// above `line`.
    fn reads_on(&self, item: &ListItem, line: usize) -> bool {
        let indent = self.indent(item.lines.start);
        let marker = markdown_list_marker(self.bytes, indent.end).map_or(2, |marker| marker.len);
        let end = self.lines.range(item.lines.start).end;
        let words = self.bytes.get(indent.end + marker..end).unwrap_or_default();
        let above = line.checked_sub(1).map(|above| self.part(above));
        words.trim_ascii().is_empty() && above == Some(Part::Other)
    }

    /// The number written on `line`, and where its digits are.
    fn number(&self, line: usize) -> Option<(Range<usize>, u64, u8)> {
        if !matches!(self.look(line).list, Some(ListMarker::Number(_))) {
            return None;
        }
        let start = self.indent(line).end;
        let digits = self.bytes[start..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        let number = std::str::from_utf8(&self.bytes[start..start + digits]).ok()?;
        let after = *self.bytes.get(start + digits)?;
        Some((start..start + digits, number.parse().ok()?, after))
    }
}

/// An item of a list as it will stand, for the numbers written before them.
struct Standing {
    line: usize,
    depth: usize,
    /// Whether it is the item that moves, rather than one under it or of the list.
    moved: bool,
}

/// What a move writes beside the lines it carries: the whitespace before a line, and numbers.
struct Rewrites<'a> {
    outline: &'a Outline<'a>,
    indents: Vec<(usize, Vec<u8>)>,
    replacements: Vec<(usize, usize, Vec<u8>)>,
}

impl Rewrites<'_> {
    fn indent(&mut self, line: usize) -> &mut Vec<u8> {
        let at = match self.indents.iter().position(|(held, _)| *held == line) {
            Some(at) => at,
            None => {
                let indent = self.outline.indent(line);
                self.indents
                    .push((line, self.outline.bytes[indent].to_vec()));
                self.indents.len() - 1
            }
        };
        &mut self.indents[at].1
    }

    /// Puts `new` in place of `old` before each of `lines` that has it.
    fn reindent(&mut self, lines: Range<usize>, old: &[u8], new: &[u8]) {
        for line in lines {
            if self.outline.part(line) == Part::Blank {
                continue;
            }
            let indent = self.indent(line);
            if indent.starts_with(old) {
                indent.splice(..old.len(), new.iter().copied());
            }
        }
    }

    /// Numbers the lists the moved item left and joined, each on from the number it began with.
    fn renumber(&mut self, order: &[Standing], left: &[usize]) {
        let mut open: Vec<(usize, Vec<usize>)> = Vec::new();
        let mut runs: Vec<Vec<usize>> = Vec::new();
        let delimiter = |at: usize| self.outline.number(order[at].line).map(|held| held.2);
        for (at, item) in order.iter().enumerate() {
            while open.last().is_some_and(|(depth, _)| *depth > item.depth) {
                runs.extend(open.pop().map(|(_, run)| run));
            }
            let same = open.last().is_some_and(|(depth, run)| {
                *depth == item.depth
                    && run
                        .last()
                        .is_some_and(|last| delimiter(*last) == delimiter(at))
            });
            if !same {
                if open.last().is_some_and(|(depth, _)| *depth == item.depth) {
                    runs.extend(open.pop().map(|(_, run)| run));
                }
                open.push((item.depth, Vec::new()));
            }
            if let Some((_, run)) = open.last_mut() {
                run.push(at);
            }
        }
        runs.extend(open.into_iter().map(|(_, run)| run));
        for run in runs {
            let joined = run.iter().any(|at| order[*at].moved);
            let touched = joined || run.iter().any(|at| left.contains(&order[*at].line));
            if !touched || delimiter(run[0]).is_none() {
                continue;
            }
            self.count(order, &run, left);
        }
    }

    fn count(&mut self, order: &[Standing], run: &[usize], left: &[usize]) {
        // Those that were in it already: the moved item too, where it stays in its list.
        let stays = run
            .iter()
            .any(|at| !order[*at].moved && left.contains(&order[*at].line));
        let mut held: Vec<(usize, u64)> = run
            .iter()
            .map(|at| &order[*at])
            .filter(|item| !item.moved || stays)
            .filter_map(|item| Some((item.line, self.outline.number(item.line)?.1)))
            .collect();
        held.sort_unstable();
        let first = held.first().map_or(1, |(_, number)| *number);
        let same = held.len() > 1 && held.iter().all(|(_, number)| *number == first);
        for (count, at) in run.iter().enumerate() {
            let line = order[*at].line;
            let Some((digits, number, _)) = self.outline.number(line) else {
                continue;
            };
            let wanted = match same {
                true => first,
                false => first.saturating_add(count as u64),
            };
            if number == wanted {
                continue;
            }
            let wanted = wanted.to_string().into_bytes();
            // What is nested under a longer number stands as far to the right as its words.
            let longer = wanted.len().saturating_sub(digits.len());
            if longer > 0
                && let Some(item) = self.outline.item(line)
            {
                let old = self.indent(line).clone();
                let new = [&old[..], &vec![b' '; longer]].concat();
                for held in item.lines.start + 1..item.lines.end {
                    if !self.indent(held).contains(&b'\t') {
                        self.reindent(held..held + 1, &old, &new);
                    }
                }
            }
            self.replacements.push((digits.start, digits.len(), wanted));
        }
    }

    /// The whitespace first: a number is found again by where its digits stand, which writing over
    /// them would lose.
    fn finish(self) -> Vec<(usize, usize, Vec<u8>)> {
        let mut rewrites = Vec::new();
        for (line, new) in self.indents {
            let range = self.outline.indent(line);
            let old = &self.outline.bytes[range.clone()];
            let same = old.iter().zip(&new).take_while(|(old, new)| old == new);
            let same = same.count();
            if same < old.len() || same < new.len() {
                rewrites.push((range.start + same, old.len() - same, new[same..].to_vec()));
            }
        }
        rewrites.extend(self.replacements);
        rewrites
    }
}

/// Lines put above the line `to`, with the blank ones that set them apart.
struct Carry {
    lines: Range<usize>,
    to: usize,
    /// Blank lines right before or after `lines`.
    blanks: Range<usize>,
    /// Whether the blank ones stand after them there.
    blanks_after: bool,
    /// What is written over the text as it was: where, over how much of it, and what.
    rewrites: Vec<(usize, usize, Vec<u8>)>,
    deeper: isize,
}

fn carry_item(
    outline: &Outline<'_>,
    item: &ListItem,
    to: usize,
    depth: usize,
    indentation: TextIndentation,
) -> Carry {
    let lines = item.lines.clone();
    let stands = to == lines.start;
    let blank = |at: &usize| outline.part(*at) == Part::Blank;
    let after = (lines.end..outline.lines.count()).take_while(blank).count();
    let before = (0..lines.start).rev().take_while(blank).count();
    let blanks = match () {
        _ if stands => lines.end..lines.end,
        _ if outline.below(lines.end, &lines).is_some() => lines.end..lines.end + after,
        _ if outline.above(lines.start, &lines).is_some() => lines.start - before..lines.start,
        _ => lines.end..lines.end,
    };
    let mut rewrites = Rewrites {
        outline,
        indents: Vec::new(),
        replacements: Vec::new(),
    };
    if outline.written {
        let old = outline.bytes[outline.indent(lines.start)].to_vec();
        let new = outline.indent_at(item, to, depth, indentation);
        rewrites.reindent(lines.clone(), &old, &new);
        let left = outline.siblings(item);
        let own = outline.list(lines.start);
        let joined = match to {
            to if stands || (own.start..=own.end).contains(&to) => own.clone(),
            to if to < outline.lines.count() && outline.part(to) != Part::Blank => outline.list(to),
            to => outline.list(to - 1),
        };
        let standing = |line: usize| match outline.part(line) {
            Part::Item(held) if lines.contains(&line) => Some(Standing {
                line,
                depth: held - item.depth + depth,
                moved: line == lines.start,
            }),
            Part::Item(depth) => Some(Standing {
                line,
                depth,
                moved: false,
            }),
            _ => None,
        };
        if joined != own {
            let rest = own.filter(|line| !lines.contains(line));
            let order: Vec<_> = rest.filter_map(standing).collect();
            rewrites.renumber(&order, &left);
        }
        let above = (joined.start..to.min(joined.end)).filter(|line| !lines.contains(line));
        let below = (to.max(joined.start)..joined.end).filter(|line| !lines.contains(line));
        let order: Vec<_> = above
            .chain(lines.clone())
            .chain(below)
            .filter_map(standing)
            .collect();
        rewrites.renumber(&order, &left);
    }
    Carry {
        to,
        blanks_after: outline.below(to, &lines).is_some(),
        blanks,
        rewrites: rewrites.finish(),
        deeper: depth as isize - item.depth as isize,
        lines,
    }
}

impl Core {
    fn outlined<T>(&mut self, line: usize, read: impl FnOnce(&Outline<'_>) -> T) -> Option<T> {
        let highlight = self.highlight();
        let lines = self.lines();
        if line >= lines.count() {
            return None;
        }
        let document = self.document.read()?;
        // What the highlight holds is not read again, as this is asked for each gap in view
        // wherever an item is carried.
        let held = highlight.bytes();
        let read_whole;
        let bytes = match &held {
            Some(bytes) => &bytes[..],
            None => {
                read_whole = DocumentView::new(&*document);
                read_whole.bytes()
            }
        };
        let quote = highlight.line_look(lines.start(line)).quote;
        Some(read(&Outline {
            highlight: &highlight,
            lines: &lines,
            bytes,
            written: document.formats().is_none(),
            quote,
        }))
    }

    /// The item of a list whose marker is on `line`.
    pub fn list_item(&mut self, line: usize) -> Option<ListItem> {
        self.outlined(line, |outline| outline.item(line))?
    }

    /// The gap above `line` (past the last, after it), if it is one of a list that `item` can be
    /// put in. The gap an item stands in, above it or below, is told as the one above it.
    pub fn list_gap(&mut self, item: &ListItem, line: usize) -> Option<ListGap> {
        self.outlined(item.lines.start, |outline| outline.gap(item, line))?
    }

    pub(super) fn move_item(&mut self, position: Position, to: Position, depth: usize) {
        let lines = self.lines();
        let Some((line, to)) = self.document.read().map(|read| {
            let to = to.resolve(&*read);
            let after = to == read.len() && lines.start(lines.count() - 1) < to;
            (
                lines.line_of(position.resolve(&*read)),
                lines.line_of(to) + usize::from(after),
            )
        }) else {
            return;
        };
        let Some(item) = self.list_item(line) else {
            return;
        };
        let indentation = self.indentation();
        let carry = self.outlined(line, |outline| {
            let gap = outline.gap(&item, to)?;
            let depth = depth.clamp(*gap.depths.start(), *gap.depths.end());
            ((gap.line, depth) != (item.lines.start, item.depth))
                .then(|| carry_item(outline, &item, gap.line, depth, indentation))
        });
        if let Some(Some(carry)) = carry {
            self.carry(carry);
        }
    }

    /// Moves the lines the cursors are in past the line beside them; within one item of a list,
    /// the item to the next place it can stand in as deep as it is.
    pub(super) fn move_lines(&mut self, direction: UDDirection) {
        let lines = self.lines();
        let folds = self.folds();
        let Some(read) = self.document.read() else {
            return;
        };
        let mut touched: Option<Range<usize>> = None;
        for cursor in &self.cursor_positions {
            let range = resolve_selection(&*read, cursor.pos);
            let (first, last) = (lines.line_of(range.left), lines.line_of(range.right));
            let before = last > first && lines.start(last) == range.right;
            let held = touched.get_or_insert(first..first);
            held.start = held.start.min(first);
            held.end = held.end.max(last + usize::from(!before));
        }
        let end = read.len();
        drop(read);
        let Some(touched) = touched else {
            return;
        };
        let stepped = self.outlined(touched.start, |outline| {
            let item = outline.around(touched.start)?;
            if !item.lines.contains(&(touched.end - 1)) {
                return None;
            }
            let list = outline.list(item.lines.start);
            let deep_enough = |line: &usize| {
                outline.gap(&item, *line).is_some_and(|gap| {
                    gap.line != item.lines.start && gap.depths.contains(&item.depth)
                })
            };
            let to = match direction {
                UDDirection::Up => (list.start..item.lines.start).rev().find(deep_enough),
                UDDirection::Down => (item.lines.end..=list.end).find(deep_enough),
            };
            Some((item, to))
        });
        if let Some(Some((item, to))) = stepped {
            if let Some(to) = to {
                let from = self.position(lines.start(item.lines.start));
                let to = match to < lines.count() {
                    true => self.position(lines.start(to)),
                    false => self.position(end),
                };
                self.move_item(from, to, item.depth);
            }
            return;
        }
        let whole = |lines: Range<usize>| {
            let mut whole = lines;
            for Fold { line, last, .. } in &folds {
                if whole.contains(line) || (*line < whole.start && whole.start <= *last) {
                    whole = whole.start.min(*line)..whole.end.max(last + 1);
                }
            }
            whole
        };
        let moved = whole(touched);
        let to = match direction {
            UDDirection::Up if moved.start == 0 => return,
            UDDirection::Down if moved.end == lines.count() => return,
            UDDirection::Up => whole(moved.start - 1..moved.start).start,
            UDDirection::Down => whole(moved.end..moved.end + 1).end,
        };
        self.carry(Carry {
            blanks: moved.end..moved.end,
            blanks_after: true,
            lines: moved,
            to,
            rewrites: Vec::new(),
            deeper: 0,
        });
    }

    fn carry(&mut self, carry: Carry) {
        let history_cursors = self.cursor_positions.clone();
        let text = self.lines();
        let schema = self.schema();
        let Some(read) = self.document.read() else {
            return;
        };
        let Carry { lines, blanks, .. } = &carry;
        let stands = carry.to == lines.start;
        let from = lines.start.min(blanks.start)..lines.end.max(blanks.end);
        let touched = from.start.min(carry.to)..from.end.max(carry.to);
        let order: Vec<usize> = {
            let rest = touched.clone().filter(|line| !from.contains(line));
            let (above, below): (Vec<_>, Vec<_>) = rest.partition(|line| *line < carry.to);
            let (first, last) = match carry.blanks_after {
                true => (lines, blanks),
                false => (blanks, lines),
            };
            let moved = first.clone().chain(last.clone());
            above.into_iter().chain(moved).chain(below).collect()
        };
        let worn: Vec<Worn> = read.formats().map_or_else(Vec::new, |formats| {
            let worn = order.iter().map(|line| {
                let mut worn = Worn::of(&formats, text.range(*line));
                if lines.contains(line) {
                    worn.deepen(&*schema, carry.deeper);
                }
                worn
            });
            worn.collect()
        });
        let len = read.len();
        let start = text.start(touched.start);
        // The last line ends in no newline: one is written after it for the move, and the one
        // the text then ends in is taken off.
        let unended = !stands && touched.end == text.count();
        let byte = |line: usize| match line < text.count() {
            true => text.start(line),
            false => len + 1,
        };
        let hull = byte(from.start)..byte(from.end);
        let (item, gap) = (
            byte(lines.end) - byte(lines.start),
            byte(blanks.end) - byte(blanks.start),
        );
        let to = byte(carry.to);
        let landed = match to < hull.start {
            true => to,
            false => to.saturating_sub(hull.len()),
        };
        let blanks_first = blanks.start < lines.start;
        let rewrites: Vec<(Position, usize, &[u8])> = carry
            .rewrites
            .iter()
            .map(|(index, delete, insert)| (Position::at(&*read, *index), *delete, &insert[..]))
            .collect();
        // A cursor at the end of the text is at the end of its last line, and goes with it.
        let ends = |held: &Position| held.resolve(&*read) == len;
        let cursors: Vec<(bool, bool)> = self
            .cursor_positions
            .iter()
            .map(|cursor| (ends(&cursor.pos.anchor), ends(&cursor.pos.focus)))
            .collect();
        let folds: Vec<bool> = self.collapse_state.iter().map(ends).collect();
        drop(read);
        let mut end = None;
        self.prepare_history_group(UndoClassification::AlwaysSplit);
        self.typing = None;
        self.document.edit(history_cursors, &mut |edit| {
            if unended {
                edit.replace(len, 0, b"\n");
                end = Some(Position::at(edit.document(), len));
            }
            if !stands {
                edit.move_range(hull.clone(), to);
                match (blanks_first, carry.blanks_after) {
                    (true, true) => edit.move_range(landed..landed + gap, landed + gap + item),
                    (false, false) => edit.move_range(landed..landed + item, landed + item + gap),
                    _ => {}
                }
            }
            for (at, delete, insert) in &rewrites {
                let at = at.resolve(edit.document());
                edit.replace(at, *delete, insert);
            }
            if unended {
                let last = edit.document().len() - 1;
                edit.replace(last, 1, b"");
            }
            wear(edit, &*schema, start, &worn);
        });
        let Some(end) = end else {
            return;
        };
        for (cursor, (anchor, focus)) in self.cursor_positions.iter_mut().zip(cursors) {
            if anchor {
                cursor.pos.anchor = end;
            }
            if focus {
                cursor.pos.focus = end;
            }
        }
        for (fold, ends) in self.collapse_state.iter_mut().zip(folds) {
            if ends {
                *fold = end;
            }
        }
    }
}
