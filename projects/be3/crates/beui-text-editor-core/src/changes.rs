use std::collections::VecDeque;
use std::ops::Range;

use crate::Splice;

/// One stretch that differs between two states of a text: what it was, and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextChange {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

/// How many stretches are kept apart. Past it the two closest are told as one, with what lies
/// between them.
const APART: usize = 32;

/// What differs between two states of a text, however many edits lie between them: stretches
/// apart from each other, in the order of the text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextChanges(Vec<TextChange>);

impl TextChanges {
    pub const NONE: Self = Self(Vec::new());

    pub fn replace(index: usize, delete: usize, insert: usize) -> Self {
        let mut changes = Self::NONE;
        changes.push(index..index + delete, insert);
        changes
    }

    pub fn of(splices: &[Splice]) -> Self {
        let mut changes = Self::NONE;
        for splice in splices {
            changes.push(splice.at..splice.at + splice.removed, splice.inserted);
        }
        changes
    }

    pub fn between(old: &[u8], new: &[u8]) -> Self {
        let prefix = old
            .iter()
            .zip(new)
            .take_while(|(before, after)| before == after)
            .count();
        let suffix = old[prefix..]
            .iter()
            .rev()
            .zip(new[prefix..].iter().rev())
            .take_while(|(before, after)| before == after)
            .count();
        Self::replace(
            prefix,
            old.len() - suffix - prefix,
            new.len() - suffix - prefix,
        )
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, TextChange> {
        self.0.iter()
    }

    /// Adds `next` made to what these left.
    pub fn then(&mut self, next: &Self) {
        // From the last, so each still finds its place where these left it.
        for change in next.0.iter().rev() {
            self.push(change.old.clone(), change.new.len());
        }
    }

    /// Where a byte of the old text is in the new one, unless what it was in changed.
    pub fn moved(&self, index: usize) -> Option<usize> {
        let after = self.0.partition_point(|change| change.old.end <= index);
        match self.0.get(after) {
            Some(change) if change.old.start < index => None,
            _ => Some(match after.checked_sub(1) {
                Some(last) if self.0[last].old == (index..index) => {
                    index + self.0[last].new.start - self.0[last].old.start
                }
                Some(last) => index - self.0[last].old.end + self.0[last].new.end,
                None => index,
            }),
        }
    }

    /// `inserted` bytes in place of `replaced`, in the new text.
    fn push(&mut self, replaced: Range<usize>, inserted: usize) {
        if replaced.is_empty() && inserted == 0 {
            return;
        }
        let first = self
            .0
            .partition_point(|change| change.new.end < replaced.start);
        let last = self
            .0
            .partition_point(|change| change.new.start <= replaced.end);
        // Where a byte beside the stretches it meets was, before and after them.
        let before = |index: usize| match first.checked_sub(1) {
            Some(held) => index - self.0[held].new.end + self.0[held].old.end,
            None => index,
        };
        let after = |index: usize| match last.checked_sub(1) {
            Some(held) => index - self.0[held].new.end + self.0[held].old.end,
            None => index,
        };
        let met = &self.0[first..last];
        let start = met.first().map_or(replaced.start, |change| {
            change.new.start.min(replaced.start)
        });
        let end = met
            .last()
            .map_or(replaced.end, |change| change.new.end.max(replaced.end));
        let joined = TextChange {
            old: before(start)..after(end),
            new: start..end - replaced.len() + inserted,
        };
        let kept = !(joined.old.is_empty() && joined.new.is_empty());
        for change in &mut self.0[last..] {
            change.new.start = change.new.start - replaced.len() + inserted;
            change.new.end = change.new.end - replaced.len() + inserted;
        }
        self.0.splice(first..last, kept.then_some(joined));
        if self.0.len() > APART {
            let closest = (1..self.0.len())
                .min_by_key(|at| self.0[*at].old.start - self.0[at - 1].old.end)
                .expect("there are several");
            let next = self.0.remove(closest);
            self.0[closest - 1].old.end = next.old.end;
            self.0[closest - 1].new.end = next.new.end;
        }
    }
}

const CHANGES_KEPT: usize = 256;

#[derive(Default)]
pub struct ChangeLog {
    entries: VecDeque<(u64, Option<TextChanges>)>,
}

impl ChangeLog {
    pub fn record(&mut self, revision: u64, changes: Option<TextChanges>) {
        if self.entries.len() >= CHANGES_KEPT {
            self.entries.pop_front();
        }
        self.entries.push_back((revision, changes));
    }

    pub fn since(&self, from: u64, to: u64) -> Option<TextChanges> {
        if from == to {
            return Some(TextChanges::NONE);
        }
        let first = self
            .entries
            .iter()
            .position(|(revision, _)| *revision == from + 1)?;
        let mut total = TextChanges::NONE;
        for ((revision, changes), expected) in self.entries.iter().skip(first).zip(from + 1..) {
            if *revision != expected || *revision > to {
                return None;
            }
            total.then(changes.as_ref()?);
            if *revision == to {
                return Some(total);
            }
        }
        None
    }
}
