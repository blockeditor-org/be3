use std::ops::Range;
use std::rc::Rc;

use crate::{TextChanges, TextLanguage};

/// The most lines held in one block, and the fewest before it joins one beside it.
const BLOCK: usize = 256;
const FEW: usize = BLOCK / 4;

/// The depth of a line of nothing but blanks, which is part of what it stands in.
const BLANK: u32 = u32::MAX;
/// The depth of a line of markdown that is no heading.
const BODY: u32 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Line {
    /// Its bytes, with the newline that ends it.
    len: u32,
    /// How deep it stands: a line folds the deeper ones after it.
    depth: u32,
}

#[derive(Debug)]
struct Block {
    lines: Vec<Line>,
    bytes: usize,
    least: u32,
}

impl Block {
    fn new(lines: &[Line]) -> Rc<Self> {
        Rc::new(Self {
            bytes: lines.iter().map(|line| line.len as usize).sum(),
            least: lines.iter().map(|line| line.depth).min().unwrap_or(BLANK),
            lines: lines.to_vec(),
        })
    }
}

/// Where a line is in its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineRange {
    pub start: usize,
    /// Before the newline that ends it.
    pub end: usize,
    /// Whether one ends it: only the last line has none.
    pub newline: bool,
}

/// The lines of a text, and which of them fold others. A text has at least one, and one that
/// ends in a newline has an empty one after it.
///
/// They are held in blocks, which states of a text share where nothing changed: an edit reads
/// again only the lines it touches.
#[derive(Clone, Debug)]
pub struct Lines {
    blocks: Vec<Rc<Block>>,
    count: usize,
    language: TextLanguage,
    folding: Folding,
}

/// How the lines of a text fold: the same one for as long as edits leave each line as deep as it
/// was and add or take none.
#[derive(Clone, Debug, Default)]
pub struct Folding(Rc<()>);

impl PartialEq for Folding {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Default for Lines {
    fn default() -> Self {
        Self::new(b"", TextLanguage::default())
    }
}

impl Lines {
    pub fn new(bytes: &[u8], language: TextLanguage) -> Self {
        let lines = read(bytes, language);
        Self {
            blocks: lines.chunks(BLOCK).map(Block::new).collect(),
            count: lines.len(),
            language,
            folding: Folding::default(),
        }
    }

    pub(crate) fn language(&self) -> TextLanguage {
        self.language
    }

    pub fn folding(&self) -> Folding {
        self.folding.clone()
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// The line `byte` is in, the last for one past the end.
    pub fn line_of(&self, byte: usize) -> usize {
        let (mut line, mut start) = (0, 0);
        for block in &self.blocks {
            if start + block.bytes > byte {
                for held in &block.lines {
                    start += held.len as usize;
                    if start > byte {
                        return line;
                    }
                    line += 1;
                }
            }
            line += block.lines.len();
            start += block.bytes;
        }
        self.count - 1
    }

    /// Where `line` is; the end of the text for one past the last.
    pub fn range(&self, line: usize) -> LineRange {
        let (mut first, mut start) = (0, 0);
        for block in &self.blocks {
            if let Some(held) = block.lines.get(line - first) {
                let before = &block.lines[..line - first];
                start += before.iter().map(|line| line.len as usize).sum::<usize>();
                return place(start, *held, line + 1 < self.count);
            }
            first += block.lines.len();
            start += block.bytes;
        }
        place(start, Line { len: 0, depth: 0 }, false)
    }

    pub fn start(&self, line: usize) -> usize {
        self.range(line).start
    }

    /// Where every line is, from the first.
    pub fn ranges(&self) -> impl Iterator<Item = LineRange> {
        let lines = self.blocks.iter().flat_map(|block| &block.lines);
        lines.enumerate().scan(0, |start, (line, held)| {
            let range = place(*start, *held, line + 1 < self.count);
            *start += held.len as usize;
            Some(range)
        })
    }

    /// Whether lines after `line` fold under it: deeper ones, up to the next that is not.
    pub fn folds(&self, line: usize) -> bool {
        let depth = self.depth(line);
        let next = self.find(line + 1, |held| held != BLANK);
        next.is_some_and(|next| self.depth(next) > depth)
    }

    /// Where those of `lines` start that others fold under.
    pub(crate) fn fold_starts(&self, lines: Range<usize>) -> Vec<usize> {
        let mut starts = Vec::new();
        let (block, within) = self.block_of(lines.start);
        let mut start = self.start(lines.start);
        let mut above: Option<(usize, u32)> = None;
        let held = self.blocks[block..].iter().flat_map(|block| &block.lines);
        for (line, held) in (lines.start..).zip(held.skip(within)) {
            if held.depth != BLANK {
                starts.extend(
                    above
                        .take_if(|above| above.1 < held.depth)
                        .map(|above| above.0),
                );
                if line >= lines.end {
                    break;
                }
                above = Some((start, held.depth));
            }
            start += held.len as usize;
        }
        starts
    }

    /// The last of the lines that fold under `line`, if any do.
    pub fn fold_end(&self, line: usize) -> Option<usize> {
        if !self.folds(line) {
            return None;
        }
        let depth = self.depth(line);
        let mut last = self
            .find(line + 1, |held| held <= depth)
            .unwrap_or(self.count)
            - 1;
        while self.depth(last) == BLANK {
            last -= 1;
        }
        Some(last)
    }

    /// The first line from `from` on of a depth that is `wanted`, which must hold for a block's
    /// least depth whenever it holds for any line in it.
    fn find(&self, from: usize, wanted: impl Fn(u32) -> bool) -> Option<usize> {
        let mut first = 0;
        for block in &self.blocks {
            let skipped = from.saturating_sub(first);
            if skipped < block.lines.len() && wanted(block.least) {
                let mut lines = block.lines[skipped..].iter();
                if let Some(found) = lines.position(|line| wanted(line.depth)) {
                    return Some(first + skipped + found);
                }
            }
            first += block.lines.len();
        }
        None
    }

    fn depth(&self, line: usize) -> u32 {
        let (block, within) = self.block_of(line);
        self.blocks[block].lines[within].depth
    }

    /// The block `line` is in, and which of its lines it is.
    fn block_of(&self, line: usize) -> (usize, usize) {
        let mut within = line;
        for (at, block) in self.blocks.iter().enumerate() {
            if within < block.lines.len() {
                return (at, within);
            }
            within -= block.lines.len();
        }
        panic!("line {line} of {}", self.count);
    }

    /// The lines of `bytes`, which `changes` made of the text these are of.
    pub fn after(&self, bytes: &[u8], changes: &TextChanges) -> Self {
        // The lines each change touches, and the bytes that are there now. Those that touch the
        // same line are one.
        let mut touched: Vec<(Range<usize>, Range<usize>)> = Vec::new();
        for change in changes.iter() {
            let (first, last) = (self.line_of(change.old.start), self.line_of(change.old.end));
            let end = self.range(last);
            let end = end.end + usize::from(end.newline) - change.old.end + change.new.end;
            match touched.last_mut() {
                Some((lines, now)) if first < lines.end => {
                    lines.end = last + 1;
                    now.end = end;
                }
                _ => {
                    let start = self.start(first) + change.new.start - change.old.start;
                    touched.push((first..last + 1, start..end));
                }
            }
        }
        let mut after = self.clone();
        for (lines, now) in touched.into_iter().rev() {
            let ended = lines.end < after.count;
            let mut read = read(&bytes[now], self.language);
            if ended {
                // What follows the last newline is the next line, which is still there.
                read.pop();
            }
            after.splice(lines, &read);
        }
        after
    }

    fn splice(&mut self, replaced: Range<usize>, lines: &[Line]) {
        let (mut first, before) = self.block_of(replaced.start);
        let (mut last, after) = self.block_of(replaced.end - 1);
        let held = self.blocks[first..=last]
            .iter()
            .flat_map(|block| &block.lines);
        let kept = replaced.len() == lines.len()
            && (held.skip(before).zip(lines)).all(|(held, now)| held.depth == now.depth);
        if !kept {
            self.folding = Folding::default();
        }
        let mut joined = self.blocks[first].lines[..before].to_vec();
        joined.extend_from_slice(lines);
        joined.extend_from_slice(&self.blocks[last].lines[after + 1..]);
        if joined.len() < FEW && last + 1 < self.blocks.len() {
            last += 1;
            joined.extend_from_slice(&self.blocks[last].lines);
        } else if joined.len() < FEW && first > 0 {
            first -= 1;
            joined.splice(..0, self.blocks[first].lines.iter().copied());
        }
        let blocks = joined.len().div_ceil(BLOCK).max(1);
        let each = joined.len().div_ceil(blocks).max(1);
        self.blocks
            .splice(first..=last, joined.chunks(each).map(Block::new));
        self.count = self.count - replaced.len() + lines.len();
    }
}

fn place(start: usize, line: Line, newline: bool) -> LineRange {
    LineRange {
        start,
        end: start + line.len as usize - usize::from(newline),
        newline,
    }
}

fn read(bytes: &[u8], language: TextLanguage) -> Vec<Line> {
    let mut start = 0;
    let ends = memchr::memchr_iter(b'\n', bytes).map(|newline| newline + 1);
    ends.chain([bytes.len()])
        .map(|end| {
            let line = &bytes[start..end];
            start = end;
            Line {
                len: u32::try_from(line.len()).expect("a line is shorter than 4 GiB"),
                depth: depth(line, language),
            }
        })
        .collect()
}

/// How deep a line stands, from its own bytes: by its indentation, or for markdown by its
/// heading's level, below which everything else is.
fn depth(line: &[u8], language: TextLanguage) -> u32 {
    if language == TextLanguage::RichText {
        return BLANK;
    }
    let mut columns = 0;
    for byte in line {
        match byte {
            b' ' => columns += 1,
            b'\t' => columns += 4 - columns % 4,
            b'\n' => return BLANK,
            _ if language == TextLanguage::Markdown => return heading_level(line).unwrap_or(BODY),
            _ => return columns.min(BLANK - 1),
        }
    }
    BLANK
}

fn heading_level(line: &[u8]) -> Option<u32> {
    let hashes = line.iter().take_while(|byte| **byte == b'#').count();
    ((1..=6).contains(&hashes) && line.get(hashes) == Some(&b' ')).then_some(hashes as u32)
}

#[cfg(test)]
mod tests;
