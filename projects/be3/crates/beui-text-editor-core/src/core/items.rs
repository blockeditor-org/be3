//! Lines carried to another place in their text: an item of a list with all that is nested under
//! it, or the lines the cursors are in.

use std::collections::{BTreeMap, HashSet};
use std::ops::{Range, RangeInclusive};

use super::rich::{Worn, deepened, wear};
use super::{
    Core, LRDirection, Position, UndoClassification, markdown_list_marker, resolve_selection,
};
use crate::document::{DocumentView, TextIndentation};
use crate::schema::{LineLook, ListMarker};
use crate::{Fold, Lines, SyntaxHighlight, UDDirection};

/// How many columns a tab goes on to a multiple of, in markdown.
const TAB: usize = 4;

/// An item of a list: its marker's line with everything beneath it that is part of it. Several
/// that follow one another at one depth are carried as one.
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

#[derive(Clone, Copy)]
struct Outline<'a> {
    highlight: &'a SyntaxHighlight,
    lines: &'a Lines,
    bytes: &'a [u8],
    /// Whether the text writes its lists, as markdown does.
    written: bool,
    quote: usize,
}

impl<'a> Outline<'a> {
    fn look(&self, line: usize) -> LineLook {
        self.highlight.line_look(self.lines.start(line))
    }

    /// Where the quote's marks before `line` end.
    fn unquoted(&self, line: usize) -> usize {
        let range = self.lines.range(line);
        let mut at = range.start;
        for _ in 0..self.look(line).quote_marks.min(self.quote) {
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
        if self.blank(line) {
            return Part::Blank;
        }
        match look {
            LineLook {
                quote, quoted_in, ..
            } if quote > self.quote => match quoted_in.get(self.quote) {
                Some(lists @ 1..) => Part::Held(lists - 1),
                _ => Part::Other,
            },
            LineLook { quote, .. } if quote < self.quote => Part::Other,
            LineLook {
                continues: true,
                depth,
                ..
            } if self.empty(line) => self.nests(line).map_or(Part::Held(depth), Part::Item),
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

    /// Whether a marker is all that is on `line`. One right under words is no item yet to the
    /// parser: it reads `- a` with `  - ` under it as a heading, and `1. ` there as more words.
    fn empty(&self, line: usize) -> bool {
        let start = self.indent(line).end;
        let end = self.lines.range(line).end;
        let marker = markdown_list_marker(self.bytes, start);
        marker.is_some_and(|marker| {
            let rest = self.bytes.get(start + marker.len..end);
            rest.is_none_or(|rest| rest.trim_ascii().is_empty())
        })
    }

    /// How deep the item whose marker is all that is on `line` is, by the items above it.
    fn nests(&self, line: usize) -> Option<usize> {
        let mut left = self.columns(line, &self.bytes[self.indent(line)]);
        let mut within = 0;
        for above in (0..line).rev() {
            let look = self.look(above);
            let beside = |look: &LineLook| look.quote == self.quote;
            let marked =
                beside(&look) && (look.list.is_some() || (look.continues && self.empty(above)));
            if !marked {
                match look.continues
                    || self.blank(above)
                    || look.quote > self.quote
                    || look.code_block
                {
                    true => continue,
                    false => break,
                }
            }
            let (at, words) = self.stands(above);
            if left < at {
                continue;
            }
            let under = usize::from(left >= words);
            if look.list.is_some() {
                return Some(look.depth + under + within);
            }
            if under == 1 {
                (left, within) = (at, within + 1);
            }
        }
        None
    }

    /// In which columns the marker on `line` and the words after it start.
    fn stands(&self, line: usize) -> (usize, usize) {
        let indent = self.indent(line);
        let at = self.columns(line, &self.bytes[indent.clone()]);
        (at, at + self.marker(indent.end))
    }

    /// How far right of a marker that starts at `start` its words do.
    fn marker(&self, start: usize) -> usize {
        // A task's box is the first of its words.
        markdown_list_marker(self.bytes, start).map_or(2, |marker| match marker.len {
            6 => 2,
            len => len,
        })
    }

    fn blank(&self, line: usize) -> bool {
        self.written && self.indent(line).end == self.lines.range(line).end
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

    /// The whole items the `touched` lines are of, one after the other in one list, in the quote
    /// that list is in: where they are not all beside the first, those they are nested under too.
    fn run(&self, touched: &Range<usize>) -> Option<(Self, ListItem)> {
        let first = touched
            .clone()
            .find(|line| self.part(*line) != Part::Blank)?;
        (0..=self.look(first).quote).rev().find_map(|quote| {
            let outline = Self { quote, ..*self };
            let mut run = outline.around(first)?;
            while let Some(next) = outline.touched_after(&run, touched) {
                let Part::Item(depth) = outline.part(next) else {
                    return None;
                };
                let above = (0..run.lines.start).rev();
                let parent = above
                    .filter(|_| depth < run.depth)
                    .find(|at| matches!(outline.part(*at), Part::Item(held) if held < run.depth));
                run = match parent {
                    Some(parent) => outline.item(parent)?,
                    None => ListItem {
                        lines: run.lines.start..outline.item(next)?.lines.end,
                        depth,
                    },
                };
            }
            Some((outline, run))
        })
    }

    /// The first of the `touched` lines past `item` that is not blank.
    fn touched_after(&self, item: &ListItem, touched: &Range<usize>) -> Option<usize> {
        (item.lines.end..touched.end).find(|line| self.part(*line) != Part::Blank)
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
        let own = blank(line..item.lines.start)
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
            // What stands under an item starts no further left than its words.
            let words = self.marker(self.indent(parent).end);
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

    /// How many columns `spaces` take at the start of `line`, past its quote's marks.
    fn columns(&self, line: usize, spaces: &[u8]) -> usize {
        let on = |from: usize, bytes: &[u8]| {
            bytes.iter().fold(from, |at, byte| match byte {
                b'\t' => (at / TAB + 1) * TAB,
                _ => at + 1,
            })
        };
        let from = on(0, &self.bytes[self.lines.start(line)..self.unquoted(line)]);
        on(from, spaces) - from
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
        let read = matches!(self.look(line).list, Some(ListMarker::Number(_)));
        if !read && !(self.empty(line) && matches!(self.part(line), Part::Item(_))) {
            return None;
        }
        let start = self.indent(line).end;
        self.bytes.get(start).filter(|byte| byte.is_ascii_digit())?;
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
}

/// What a move writes beside the lines it carries: the whitespace before a line, and numbers.
struct Rewrites<'a> {
    outline: &'a Outline<'a>,
    /// The items that move, without those nested under them.
    moved: HashSet<usize>,
    /// Those beside them in the list they are in.
    left: HashSet<usize>,
    indents: BTreeMap<usize, Vec<u8>>,
    replacements: Vec<(usize, usize, Vec<u8>)>,
}

impl Rewrites<'_> {
    fn indent(&mut self, line: usize) -> &mut Vec<u8> {
        let written = || self.outline.bytes[self.outline.indent(line)].to_vec();
        self.indents.entry(line).or_insert_with(written)
    }

    /// Puts `new` in place of `old` before each of `lines` that stands at least that far in, so
    /// that what it stands in from there stays the same.
    fn reindent(&mut self, lines: Range<usize>, old: &[u8], new: &[u8]) {
        let outline = self.outline;
        for line in lines {
            if outline.part(line) == Part::Blank {
                continue;
            }
            let indent = self.indent(line).clone();
            let wide = |spaces: &[u8]| outline.columns(line, spaces);
            let Some(within) = wide(&indent).checked_sub(wide(old)) else {
                continue;
            };
            let kept = indent.strip_prefix(old).map(|rest| [new, rest].concat());
            // Code keeps the tabs that are its own.
            let kept = kept
                .filter(|kept| outline.look(line).code_block || wide(kept) == wide(new) + within);
            *self.indent(line) = kept.unwrap_or_else(|| [new, &vec![b' '; within]].concat());
        }
    }

    /// Numbers the lists the moved items left and joined, each on from the number it began with.
    fn renumber(&mut self, order: &[Standing]) {
        let mut open: Vec<(usize, Vec<usize>)> = Vec::new();
        let mut runs: Vec<Vec<usize>> = Vec::new();
        let delimiter = |line: usize| self.outline.number(line).map(|held| held.2);
        for item in order {
            while open.last().is_some_and(|(depth, _)| *depth > item.depth) {
                runs.extend(open.pop().map(|(_, run)| run));
            }
            let beside = open.last().filter(|(depth, _)| *depth == item.depth);
            let last = beside.and_then(|(_, run)| run.last().copied());
            if last.is_none_or(|last| delimiter(last) != delimiter(item.line)) {
                if last.is_some() {
                    runs.extend(open.pop().map(|(_, run)| run));
                }
                open.push((item.depth, Vec::new()));
            }
            if let Some((_, run)) = open.last_mut() {
                run.push(item.line);
            }
        }
        runs.extend(open.into_iter().map(|(_, run)| run));
        for run in runs {
            let touched = |line: &usize| self.moved.contains(line) || self.left.contains(line);
            if run.iter().any(touched) {
                self.count(&run);
            }
        }
    }

    fn count(&mut self, run: &[usize]) {
        let Some((_, _, delimiter)) = self.outline.number(run[0]) else {
            return;
        };
        // Those that were in it, and all that were in the one it is of, as that began.
        let was = run.iter().filter(|line| !self.moved.contains(*line));
        let stays = run.iter().any(|line| self.left.contains(line));
        let of = self.left.iter().chain(&self.moved).filter(|_| stays);
        let held: BTreeMap<usize, u64> = was
            .chain(of)
            .filter_map(|line| Some((*line, self.outline.number(*line)?)))
            .filter(|(_, (_, _, held))| *held == delimiter)
            .map(|(line, (_, number, _))| (line, number))
            .collect();
        let first = held.values().next().copied().unwrap_or(1);
        let same = held.len() > 1 && held.values().all(|number| *number == first);
        for (count, line) in run.iter().enumerate() {
            let Some((digits, number, _)) = self.outline.number(*line) else {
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
                && let Some(item) = self.outline.item(*line)
            {
                let old = self.indent(*line).clone();
                let new = [&old[..], &vec![b' '; longer]].concat();
                let words = self.outline.columns(*line, &old) + wanted.len() + 2;
                for held in item.lines.start + 1..item.lines.end {
                    let indent = self.indent(held).clone();
                    let reaches = self.outline.columns(held, &indent) >= words;
                    if !(reaches && indent.contains(&b'\t')) {
                        self.reindent(held..held + 1, &old, &new);
                    }
                }
            }
            self.replacements.push((digits.start, digits.len(), wanted));
        }
    }

    /// Puts what follows `item` as deep as that was, which is under it once it is less deep, as
    /// far in as its words are then.
    fn take_under(&mut self, item: &ListItem) {
        let outline = self.outline;
        let last = item
            .lines
            .clone()
            .rev()
            .find(|line| self.moved.contains(line));
        let Some(last) = last else {
            return;
        };
        let start = outline.indent(last).end;
        let written = self.replacements.iter().find(|(at, ..)| *at == start);
        let longer = written.map_or(0, |(_, was, now)| now.len() as isize - *was as isize);
        let new = self.indent(last).clone();
        let marker = outline.marker(start).saturating_add_signed(longer);
        let new = [new, vec![b' '; marker]].concat();
        let words = outline.columns(last, &new);
        for line in item.lines.end..outline.lines.count() {
            match outline.part(line) {
                Part::Item(depth) if depth == item.depth => {}
                Part::Item(depth) | Part::Held(depth) if depth >= item.depth => continue,
                Part::Blank => continue,
                _ => break,
            }
            let old = self.indent(line).clone();
            // Further in than this it would read as code.
            let reads = words..words + TAB;
            if !reads.contains(&outline.columns(line, &old)) {
                let held = outline.item(line).map_or(line..line + 1, |held| held.lines);
                self.reindent(held, &old, &new);
            }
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
    let own = |line: &usize| outline.part(*line) == Part::Item(item.depth);
    let mut rewrites = Rewrites {
        outline,
        moved: lines.clone().filter(own).collect(),
        left: HashSet::new(),
        indents: BTreeMap::new(),
        replacements: Vec::new(),
    };
    if outline.written {
        rewrites.left = outline.siblings(item).into_iter().collect();
        let new = outline.indent_at(item, to, depth, indentation);
        for line in lines.clone().filter(own) {
            let old = &outline.bytes[outline.indent(line)];
            let held = outline.item(line).map_or(line..line + 1, |item| item.lines);
            rewrites.reindent(held, old, &new);
        }
        let own = outline.list(lines.start);
        let joined = match to {
            to if stands || (own.start..=own.end).contains(&to) => own.clone(),
            to if matches!(outline.part(to), Part::Item(_) | Part::Held(_)) => outline.list(to),
            to => outline.list(to - 1),
        };
        let standing = |line: usize| match outline.part(line) {
            Part::Item(held) if lines.contains(&line) => Some(Standing {
                line,
                depth: held - item.depth + depth,
            }),
            Part::Item(depth) => Some(Standing { line, depth }),
            _ => None,
        };
        if joined != own {
            let rest = own.filter(|line| !lines.contains(line));
            let order: Vec<_> = rest.filter_map(standing).collect();
            rewrites.renumber(&order);
        }
        let above = (joined.start..to.min(joined.end)).filter(|line| !lines.contains(line));
        let below = (to.max(joined.start)..joined.end).filter(|line| !lines.contains(line));
        let order: Vec<_> = above
            .chain(lines.clone())
            .chain(below)
            .filter_map(standing)
            .collect();
        rewrites.renumber(&order);
        if stands && depth < item.depth {
            rewrites.take_under(item);
        }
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

/// `lines`, in order, with those that meet as one, and those that are `beside` the next.
fn joined(lines: Vec<Range<usize>>, beside: &[bool]) -> Vec<Range<usize>> {
    let mut joined: Vec<Range<usize>> = Vec::new();
    let beside =
        std::iter::once(false).chain(beside.iter().copied().chain(std::iter::repeat(false)));
    for (next, beside) in lines.into_iter().zip(beside) {
        match joined.last_mut() {
            Some(last) if next.start <= last.end || beside => {
                *last = last.start.min(next.start)..last.end.max(next.end);
            }
            _ => joined.push(next),
        }
    }
    joined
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
            self.prepare_history_group(UndoClassification::AlwaysSplit);
            self.carry(carry);
        }
    }

    /// The lines the cursors are in, those of cursors right beside each other as one.
    fn touched(&mut self) -> Vec<Range<usize>> {
        let lines = self.lines();
        let Some(read) = self.document.read() else {
            return Vec::new();
        };
        let cursors = self.cursor_positions.iter().map(|cursor| {
            let range = resolve_selection(&*read, cursor.pos);
            let (first, last) = (lines.line_of(range.left), lines.line_of(range.right));
            let before = last > first && lines.start(last) == range.right;
            first..last + usize::from(!before)
        });
        let mut touched: Vec<_> = cursors.collect();
        touched.sort_unstable_by_key(|lines| lines.start);
        joined(touched, &[])
    }

    /// Moves the lines each cursor is in past the line beside them; those of items of a list with
    /// the whole items, to the next place they can stand in as deep as they are.
    pub(super) fn move_lines(&mut self, direction: UDDirection) {
        let folds = self.folds();
        let whole = |lines: Range<usize>| {
            let mut whole = lines;
            for Fold { line, last, .. } in &folds {
                if whole.contains(line) || (*line < whole.start && whole.start <= *last) {
                    whole = whole.start.min(*line)..whole.end.max(last + 1);
                }
            }
            whole
        };
        let mut blocks = self.touched();
        loop {
            let count = blocks.len();
            let Some((spread, items)) = self.outlined(0, |outline| {
                let blocks = blocks.iter().map(|block| match outline.run(block) {
                    Some((_, run)) => (run.lines, true),
                    None => (whole(block.clone()), false),
                });
                let (spread, items): (Vec<_>, Vec<_>) = blocks.unzip();
                let blank = |lines: Range<usize>| {
                    lines
                        .into_iter()
                        .all(|line| outline.part(line) == Part::Blank)
                };
                let items = items.windows(2).zip(spread.windows(2));
                let items = items.map(|(items, lines)| {
                    items == [true, true] && blank(lines[0].end..lines[1].start)
                });
                let items: Vec<bool> = items.collect();
                (spread, items)
            }) else {
                return;
            };
            blocks = joined(spread, &items);
            if blocks.len() == count {
                break;
            }
        }
        if direction == UDDirection::Down {
            blocks.reverse();
        }
        let count = self.lines().count();
        let indentation = self.indentation();
        let mut split = false;
        for block in blocks {
            let stepped = self.outlined(block.start, |outline| {
                let (outline, item) = outline.run(&block)?;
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
                Some(to.map(|to| carry_item(&outline, &item, to, item.depth, indentation)))
            });
            let carry = match stepped.flatten() {
                Some(carry) => carry,
                None => {
                    let to = match direction {
                        UDDirection::Up if block.start == 0 => None,
                        UDDirection::Down if block.end == count => None,
                        UDDirection::Up => Some(whole(block.start - 1..block.start).start),
                        UDDirection::Down => Some(whole(block.end..block.end + 1).end),
                    };
                    to.map(|to| Carry {
                        blanks: block.end..block.end,
                        blanks_after: true,
                        lines: block,
                        to,
                        rewrites: Vec::new(),
                        deeper: 0,
                    })
                }
            };
            let Some(carry) = carry else {
                continue;
            };
            if !std::mem::replace(&mut split, true) {
                self.prepare_history_group(UndoClassification::AlwaysSplit);
            }
            self.carry(carry);
        }
    }

    /// Puts the items whose markers' lines the cursors are in a list deeper or less deep, each with
    /// all that is nested under it and as far as the ones above allow, and indents any other line.
    pub(super) fn indent_lines(&mut self, direction: LRDirection) {
        let touched = self.touched();
        let split = self.outlined(0, |outline| {
            let (mut items, mut others) = (Vec::<(Outline<'_>, ListItem)>::new(), Vec::new());
            let mut done = 0;
            for touched in &touched {
                let mut line = touched.start.max(done);
                while line < touched.end {
                    let outline = Outline {
                        quote: outline.look(line).quote,
                        ..*outline
                    };
                    let Some(item) = outline.item(line) else {
                        others.push(line);
                        line += 1;
                        continue;
                    };
                    done = item.lines.end;
                    let next = outline.touched_after(&item, touched);
                    line = next.unwrap_or(touched.end);
                    let beside = items.last_mut().filter(|(held, last)| {
                        held.quote == outline.quote
                            && last.depth == item.depth
                            && (last.lines.end..item.lines.start).all(|line| outline.blank(line))
                    });
                    match beside {
                        Some((_, last)) => last.lines.end = item.lines.end,
                        None => items.push((outline, item)),
                    }
                }
            }
            let items: Vec<_> = items.into_iter().map(|(_, item)| item).collect();
            (items, others)
        });
        let Some((items, others)) = split else {
            return;
        };
        let mut split = false;
        let indentation = self.indentation();
        for item in items {
            let at = item.lines.start;
            let carry = self.outlined(at, |outline| {
                let depth = match direction {
                    LRDirection::Left => item.depth.checked_sub(1)?,
                    LRDirection::Right => {
                        let above = outline.above(at, &item.lines);
                        above.filter(|(_, above)| *above >= item.depth)?;
                        item.depth + 1
                    }
                };
                Some(carry_item(outline, &item, at, depth, indentation))
            });
            let Some(Some(carry)) = carry else {
                continue;
            };
            if !std::mem::replace(&mut split, true) {
                self.prepare_history_group(UndoClassification::AlwaysSplit);
            }
            self.carry(carry);
        }
        // Last, as words further in would be read as an item's above them.
        if !others.is_empty() {
            if !split {
                self.prepare_history_group(UndoClassification::AlwaysSplit);
            }
            self.indent_plain(&others, direction);
        }
    }

    /// The lines the cursors are in, those of an item of a list with all that is nested under it.
    pub(super) fn touched_whole(&mut self) -> Vec<Range<usize>> {
        let touched = self.touched();
        let whole = self.outlined(0, |outline| {
            let mut whole: Vec<Range<usize>> = Vec::new();
            for line in touched.into_iter().flatten() {
                if whole.last().is_some_and(|last| line < last.end) {
                    continue;
                }
                let quote = outline.look(line).quote;
                let item = Outline { quote, ..*outline }.item(line);
                whole.push(item.map_or(line..line + 1, |item| item.lines));
            }
            whole
        });
        whole.unwrap_or_default()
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
            // As far as all of them can go.
            let reach = |by: &isize| {
                let mut blocks = lines
                    .clone()
                    .filter_map(|line| formats.block_at(text.start(line)));
                blocks.all(|block| deepened(&*schema, &block.props, *by).is_some())
            };
            let steps = (0..=carry.deeper.unsigned_abs()).rev();
            let mut steps = steps.map(|by| by as isize * carry.deeper.signum());
            let deeper = steps.find(reach).unwrap_or(0);
            let worn = order.iter().map(|line| {
                let mut worn = Worn::of(&formats, text.range(*line));
                if lines.contains(line) {
                    worn.deepen(&*schema, deeper);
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
