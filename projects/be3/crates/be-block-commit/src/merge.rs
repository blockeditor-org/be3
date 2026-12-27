use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Range;

use similar::{Algorithm, DiffTag, capture_diff_slices};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Conflict<T> {
    pub at: usize,
    pub base: Vec<T>,
    pub ours: Vec<T>,
    pub theirs: Vec<T>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MergeOutcome<T> {
    pub merged: Vec<T>,
    pub conflicts: Vec<Conflict<T>>,
}

impl<T> MergeOutcome<T> {
    pub fn is_clean(&self) -> bool {
        self.conflicts.is_empty()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MergeResult<T> {
    Clean(T),
    Conflicted { value: T, conflicts: usize },
}

impl<T> MergeResult<T> {
    pub fn value(self) -> T {
        match self {
            Self::Clean(value) | Self::Conflicted { value, .. } => value,
        }
    }

    pub fn is_clean(&self) -> bool {
        matches!(self, Self::Clean(_))
    }
}

pub trait Merge: Sized {
    fn merge3(base: &Self, ours: &Self, theirs: &Self) -> MergeResult<Self>;
}

fn base_positions<T: Eq + Hash>(base: &[T], side: &[T]) -> Vec<Option<usize>> {
    let mut positions = Vec::with_capacity(base.len());
    let mut at = 0;
    for (old, new) in changed_regions(base, side) {
        positions.extend((at..).take(old.start - positions.len()).map(Some));
        positions.resize(old.end, None);
        at = new.end;
    }
    positions.extend((at..side.len()).map(Some));
    positions
}

/// A range of the old, and that of the new which stands in its place.
pub type Region = (Range<usize>, Range<usize>);

/// The most pairs, of a place in one list and one alike in the other, that are gone through: each
/// may be held on to until all are.
const PAIRS: u64 = 1 << 20;

/// An item is common if it makes more than this many pairs for each place it is in.
const COMMON: u64 = 8;

/// The most items two lists may each hold to be compared whole whatever they hold.
pub const COMPARED_WHOLE: usize = 4096;

/// Where `new` differs from `old`, in order: each region of `old` and what `new` holds in its
/// place, with what the two share left out. They share as much as they can, but for long lists
/// with many common items (blank lines): those are looked for only between what else the two
/// share. So it takes time in proportion to the lengths, however much they differ, and no clock
/// bounds it, as two devices must find the same.
pub fn changed_regions<T: Eq + Hash>(old: &[T], new: &[T]) -> Vec<Region> {
    let (held, wanted) = between_ends(old, new);
    let from = (held.start, wanted.start);
    let (old, new) = (&old[held], &new[wanted]);
    // Each item as a number of its own, and how often each of the two lists holds it: counted in 64
    // bits, as a type module's own 32 would overflow at the pairs of 65,536 equal items.
    let mut numbers = HashMap::new();
    let mut held_by: Vec<[u64; 2]> = Vec::new();
    let [old_numbers, new_numbers] = [old, new].map(|items| {
        let numbered = items.iter().map(|item| {
            let number = *numbers.entry(item).or_insert(held_by.len());
            if number == held_by.len() {
                held_by.push([0; 2]);
            }
            number
        });
        numbered.collect::<Vec<usize>>()
    });
    for (side, items) in [&old_numbers, &new_numbers].into_iter().enumerate() {
        for number in items {
            held_by[*number][side] += 1;
        }
    }
    let pairs = |[held, wanted]: &[u64; 2]| held * wanted;
    let regions = if held_by.iter().map(pairs).sum::<u64>() <= PAIRS {
        regions_shared(Algorithm::Hunt, &old_numbers, &new_numbers)
    } else if old.len().max(new.len()) <= COMPARED_WHOLE {
        regions_shared(Algorithm::Myers, &old_numbers, &new_numbers)
    } else {
        let mut unlike = held_by.len()..;
        let [old_rare, new_rare] = [old_numbers, new_numbers].map(|mut items| {
            for number in &mut items {
                let counts = &held_by[*number];
                if pairs(counts) > COMMON * counts.iter().sum::<u64>() {
                    *number = unlike.next().expect("fewer items than numbers");
                }
            }
            items
        });
        let found = regions_shared(Algorithm::Hunt, &old_rare, &new_rare).into_iter();
        let within = found.flat_map(|(held, wanted)| {
            if held.len().max(wanted.len()) > COMPARED_WHOLE {
                return vec![(held, wanted)];
            }
            let from = (held.start, wanted.start);
            let within = changed_regions(&old[held], &new[wanted]).into_iter();
            within.map(|region| moved(region, from)).collect()
        });
        within.collect()
    };
    let regions = regions.into_iter();
    regions.map(|region| moved(region, from)).collect()
}

/// What is left of two lists without what they start with and end with alike.
pub fn between_ends<T: Eq>(old: &[T], new: &[T]) -> Region {
    let alike = |(a, b): &(&T, &T)| a == b;
    let start = old.iter().zip(new).take_while(alike).count();
    let rest = old[start..].iter().rev().zip(new[start..].iter().rev());
    let end = rest.take_while(alike).count();
    (start..old.len() - end, start..new.len() - end)
}

/// Where the two differ when they share as much as they can: `Hunt` takes a step for each pair of
/// places alike, `Myers` for each item and difference. Of two that changed places either keeps
/// the first in the old, which Hunt's does when taken from the new.
fn regions_shared(algorithm: Algorithm, old: &[usize], new: &[usize]) -> Vec<Region> {
    let from_new = algorithm == Algorithm::Hunt;
    let (from, to) = if from_new { (new, old) } else { (old, new) };
    let operations = capture_diff_slices(algorithm, from, to).into_iter();
    let regions = operations.filter_map(|operation| {
        let (tag, from, to) = operation.as_tag_tuple();
        let region = if from_new { (to, from) } else { (from, to) };
        (tag != DiffTag::Equal).then_some(region)
    });
    regions.collect()
}

/// A region found within what starts at `from`.
pub fn moved((old, new): Region, from: (usize, usize)) -> Region {
    (
        old.start + from.0..old.end + from.0,
        new.start + from.1..new.end + from.1,
    )
}

pub fn merge_slices<T: Clone + Eq + Hash>(base: &[T], ours: &[T], theirs: &[T]) -> MergeOutcome<T> {
    let ours_positions = base_positions(base, ours);
    let theirs_positions = base_positions(base, theirs);

    let mut merged = Vec::new();
    let mut conflicts = Vec::new();
    let (mut base_cursor, mut ours_cursor, mut theirs_cursor) = (0usize, 0usize, 0usize);

    let anchors = (0..base.len())
        .filter_map(|index| Some((index, ours_positions[index]?, theirs_positions[index]?)));

    for (base_index, ours_index, theirs_index) in
        anchors.chain([(base.len(), ours.len(), theirs.len())])
    {
        if base_index > base_cursor || ours_index > ours_cursor || theirs_index > theirs_cursor {
            let base_region = &base[base_cursor..base_index];
            let ours_region = &ours[ours_cursor..ours_index];
            let theirs_region = &theirs[theirs_cursor..theirs_index];
            if ours_region == base_region {
                merged.extend_from_slice(theirs_region);
            } else if theirs_region == base_region || theirs_region == ours_region {
                merged.extend_from_slice(ours_region);
            } else {
                conflicts.push(Conflict {
                    at: merged.len(),
                    base: base_region.to_vec(),
                    ours: ours_region.to_vec(),
                    theirs: theirs_region.to_vec(),
                });
                merged.extend_from_slice(ours_region);
            }
        }
        if base_index < base.len() {
            merged.push(base[base_index].clone());
        }
        base_cursor = base_index + 1;
        ours_cursor = ours_index + 1;
        theirs_cursor = theirs_index + 1;
    }

    MergeOutcome { merged, conflicts }
}

pub fn split_lines(data: &[u8]) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (index, byte) in data.iter().enumerate() {
        if *byte == b'\n' {
            lines.push(data[start..=index].to_vec());
            start = index + 1;
        }
    }
    if start < data.len() {
        lines.push(data[start..].to_vec());
    }
    lines
}

pub fn join_lines(lines: &[Vec<u8>]) -> Vec<u8> {
    let mut data = Vec::new();
    for line in lines {
        data.extend_from_slice(line);
    }
    data
}

pub fn merge_lines(base: &[u8], ours: &[u8], theirs: &[u8]) -> MergeOutcome<Vec<u8>> {
    merge_slices(&split_lines(base), &split_lines(ours), &split_lines(theirs))
}

pub fn render_conflicts(
    outcome: &MergeOutcome<Vec<u8>>,
    ours_label: &str,
    theirs_label: &str,
) -> Vec<u8> {
    let mut rendered = Vec::new();
    let mut cursor = 0;
    for conflict in &outcome.conflicts {
        rendered.extend_from_slice(&join_lines(&outcome.merged[cursor..conflict.at]));
        rendered.extend_from_slice(format!("<<<<<<< {ours_label}\n").as_bytes());
        rendered.extend_from_slice(&join_lines(&conflict.ours));
        if !rendered.ends_with(b"\n") {
            rendered.push(b'\n');
        }
        rendered.extend_from_slice(b"=======\n");
        rendered.extend_from_slice(&join_lines(&conflict.theirs));
        if !rendered.ends_with(b"\n") {
            rendered.push(b'\n');
        }
        rendered.extend_from_slice(format!(">>>>>>> {theirs_label}\n").as_bytes());
        cursor = conflict.at + conflict.ours.len();
    }
    rendered.extend_from_slice(&join_lines(&outcome.merged[cursor..]));
    rendered
}
