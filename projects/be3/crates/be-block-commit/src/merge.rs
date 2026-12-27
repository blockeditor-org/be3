use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::ops::Range;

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

/// The items removed and added that `few_changes` looks for at most: it takes their square of
/// steps.
const FEW: usize = 64;

/// Where `new` differs from `old`, in order: each region of `old` and what `new` holds in its
/// place, with what the two share left out. It takes time in proportion to their lengths however
/// much they differ: past `FEW` changes, what they share is found around the items each holds
/// once, and what has more than that between two of those is one region.
pub fn changed_regions<T: Eq + Hash>(old: &[T], new: &[T]) -> Vec<Region> {
    if let Some(few) = few_changes(old, new) {
        return few;
    }
    let mut regions: Vec<Region> = Vec::new();
    let mut from = (0, 0);
    for (a, b) in shared_once(old, new)
        .into_iter()
        .chain([(old.len(), new.len())])
    {
        let within = few_changes(&old[from.0..a], &new[from.1..b])
            .unwrap_or_else(|| vec![(0..a - from.0, 0..b - from.1)]);
        regions.extend(within.into_iter().map(|region| moved(region, from)));
        from = (a + 1, b + 1);
    }
    regions
}

/// A region found within what starts at `from`.
pub fn moved((old, new): Region, from: (usize, usize)) -> Region {
    (
        old.start + from.0..old.end + from.0,
        new.start + from.1..new.end + from.1,
    )
}

/// Where each holds the items both hold exactly once: the most of them that stand in the same
/// order in both.
fn shared_once<T: Eq + Hash>(old: &[T], new: &[T]) -> Vec<(usize, usize)> {
    let mut held: HashMap<&T, [Option<usize>; 2]> = HashMap::new();
    let mut again = HashSet::new();
    for (side, items) in [old, new].into_iter().enumerate() {
        for (at, item) in items.iter().enumerate() {
            if held.entry(item).or_default()[side].replace(at).is_some() {
                again.insert(item);
            }
        }
    }
    let shared = old.iter().enumerate().filter_map(|(at, item)| {
        let other = held[item][1].filter(|_| !again.contains(item))?;
        Some((at, other))
    });
    // The longest increasing run: the pair each length ends lowest with, and the one before each.
    let mut pairs: Vec<((usize, usize), Option<usize>)> = Vec::new();
    let mut ends: Vec<usize> = Vec::new();
    for pair in shared {
        let length = ends.partition_point(|end| pairs[*end].0.1 < pair.1);
        let before = length.checked_sub(1).map(|shorter| ends[shorter]);
        match ends.get_mut(length) {
            Some(end) => *end = pairs.len(),
            None => ends.push(pairs.len()),
        }
        pairs.push((pair, before));
    }
    let mut at = ends.last().copied();
    let mut run: Vec<(usize, usize)> = std::iter::from_fn(|| {
        let (pair, before) = pairs[at?];
        at = before;
        Some(pair)
    })
    .collect();
    run.reverse();
    run
}

/// `changed_regions` with the fewest items removed and added there are, none if there are more
/// than `FEW` (Myers, "An O(ND) Difference Algorithm and Its Variations").
pub fn few_changes<T: Eq>(old: &[T], new: &[T]) -> Option<Vec<Region>> {
    let alike = |(a, b): (&T, &T)| a == b;
    let start = old.iter().zip(new).take_while(|pair| alike(*pair)).count();
    let (old, new) = (&old[start..], &new[start..]);
    let end = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take_while(|pair| alike(*pair))
        .count();
    let (old, new) = (&old[..old.len() - end], &new[..new.len() - end]);
    if old.is_empty() || new.is_empty() {
        let whole = moved((0..old.len(), 0..new.len()), (start, start));
        let differ = !old.is_empty() || !new.is_empty();
        return Some(differ.then_some(whole).into_iter().collect());
    }
    // How far into `old` each path of as many changes gets, by how many more of them removed
    // than added: -changes, -changes + 2 ... changes.
    let mut paths: Vec<Vec<usize>> = Vec::new();
    // Whether the path `at` of `changes` adds last, and how far the one it goes on from got.
    let onward = |paths: &[Vec<usize>], changes: usize, at: usize| -> (bool, usize) {
        let Some(before) = changes.checked_sub(1).map(|changes| &paths[changes]) else {
            return (false, 0);
        };
        let removes = at.checked_sub(1).map(|at| before[at]);
        match (removes, before.get(at)) {
            (Some(removes), Some(adds)) if *adds > removes + 1 => (true, *adds),
            (Some(removes), _) => (false, removes),
            (None, adds) => (true, adds.copied().unwrap_or(0)),
        }
    };
    let new_at = |old_at: usize, changes: usize, at: usize| old_at + changes - 2 * at;
    let (changes, mut at) = 'found: {
        for changes in 0..=FEW.min(old.len() + new.len()) {
            let mut reached = Vec::with_capacity(changes + 1);
            for at in 0..=changes {
                let (adds, from) = onward(&paths, changes, at);
                let mut old_at = from + usize::from(changes > 0 && !adds);
                // Paths that ran off either end go nowhere more.
                while let (Some(a), Some(b)) = (
                    old.get(old_at),
                    (old_at + changes)
                        .checked_sub(2 * at)
                        .and_then(|at| new.get(at)),
                ) && a == b
                {
                    old_at += 1;
                }
                reached.push(old_at);
                if old_at == old.len() && old_at + changes == new.len() + 2 * at {
                    paths.push(reached);
                    break 'found (changes, at);
                }
            }
            paths.push(reached);
        }
        return None;
    };
    let mut regions: Vec<Region> = Vec::new();
    for changes in (1..=changes).rev() {
        let (adds, from) = onward(&paths, changes, at);
        at -= usize::from(!adds);
        let from = (from, new_at(from, changes - 1, at));
        let to = (from.0 + usize::from(!adds), from.1 + usize::from(adds));
        match regions.last_mut() {
            Some((old, new)) if (old.start, new.start) == to => {
                (old.start, new.start) = from;
            }
            _ => regions.push((from.0..to.0, from.1..to.1)),
        }
    }
    regions.reverse();
    Some(
        regions
            .into_iter()
            .map(|region| moved(region, (start, start)))
            .collect(),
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
