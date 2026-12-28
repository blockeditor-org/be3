use std::borrow::Cow;
use std::ops::Range;

use super::{Sequence, Splice};

/// A search a sequence keeps the finds of as it is edited (`Sequence::found`).
#[derive(Debug)]
pub struct Search<T> {
    /// How far from an edit a find it may change ends: what `find` finds, and where, is settled by
    /// the items this far before its end and the one after it.
    pub reach: usize,
    /// Each find, in order and apart from each other.
    pub find: fn(&[T]) -> Vec<Range<usize>>,
}

impl<T> Clone for Search<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Search<T> {}

#[derive(Clone)]
pub(super) struct Found<T> {
    search: Search<T>,
    finds: Vec<Range<usize>>,
}

impl<T: Clone> Sequence<T> {
    /// Where `search` finds something: all of it is gone through the first time, and after an
    /// edit only what is around it. A sequence is searched for one thing.
    pub fn found(&self, search: Search<T>) -> &[Range<usize>] {
        let found = self.found.get_or_init(|| {
            Box::new(Found {
                search,
                finds: (search.find)(&self.visible()),
            })
        });
        &found.finds
    }

    /// The items in `range`, borrowed when they are held in one piece.
    pub fn items_in(&self, range: Range<usize>) -> Cow<'_, [T]> {
        assert!(range.end <= self.len());
        let chunk = self.chunk(range.start);
        if chunk.len() >= range.len() {
            return Cow::Borrowed(&chunk[..range.len()]);
        }
        let mut items = chunk.to_vec();
        while items.len() < range.len() {
            let chunk = self.chunk(range.start + items.len());
            items.extend_from_slice(&chunk[..chunk.len().min(range.len() - items.len())]);
        }
        Cow::Owned(items)
    }

    /// Searches again around `splices`, just made.
    pub(super) fn search_again(&mut self, splices: &[Splice]) {
        let Some(mut found) = self.found.take() else {
            return;
        };
        let Search { reach, find } = found.search;
        let finds = &mut found.finds;
        let mut edited: Option<Range<usize>> = None;
        for splice in splices {
            let removed = splice.at + splice.removed;
            let moved = |at: usize| match at < removed {
                true => at.min(splice.at),
                false => at - splice.removed + splice.inserted,
            };
            let from = finds.partition_point(|held| held.end < splice.at);
            for held in &mut finds[from..] {
                *held = moved(held.start)..moved(held.end);
            }
            let start = edited
                .as_ref()
                .map_or(splice.at, |held| held.start.min(splice.at));
            let end = splice.at + splice.inserted;
            edited = Some(start..edited.map_or(end, |held| end.max(moved(held.end))));
        }
        if let Some(edited) = edited {
            let again = edited.start..=edited.end + reach;
            let from = edited.start.saturating_sub(reach);
            let around = from..(again.end() + 1).min(self.len());
            let anew = find(&self.items_in(around)).into_iter();
            let anew = anew.map(|held| held.start + from..held.end + from);
            let first = finds.partition_point(|held| held.end < *again.start());
            let last = finds.partition_point(|held| held.end <= *again.end());
            finds.splice(first..last, anew.filter(|held| again.contains(&held.end)));
        }
        self.found = found.into();
    }
}
