use std::collections::{BTreeMap, BTreeSet, HashSet};

use be_block_commit::merge::{join_lines, split_lines};
use be_block_commit::{merge_lines, merge_slices, render_conflicts};
use be_lib_diff::changed_regions;

use be_lib_sequence::marks::{Rich, Scope, Seed};

use crate::{
    Encoded, Items, Kept, KeptField, Kind, Object, ObjectId, Objects, Place, Sequence, Tree, Value,
};

/// How a merge settles what both sides changed, and how many such places it met.
#[derive(Default)]
pub(crate) struct Conflicts {
    pub(crate) count: usize,
    /// Merging toward `theirs` (`Document::merged_toward`): texts a character at a time rather
    /// than a line, and where both sides changed the same thing, theirs, never conflict text.
    toward: bool,
    /// Merging toward theirs, why theirs cannot be carried into ours: an object theirs changed
    /// that ours removed.
    pub(crate) refused: Option<String>,
}

impl Conflicts {
    /// `ours` and `theirs` where both changed the same thing: ours, or theirs when merging
    /// toward them.
    pub(crate) fn settle<'a, T>(&mut self, ours: &'a T, theirs: &'a T) -> &'a T {
        self.count += 1;
        match self.toward {
            true => theirs,
            false => ours,
        }
    }
}

pub(crate) fn merge3(
    root: fn() -> Kind,
    base: &Tree,
    ours: &Tree,
    theirs: &Tree,
    toward: bool,
) -> (Tree, Conflicts) {
    let mut conflicts = Conflicts {
        toward,
        ..Conflicts::default()
    };
    let ids: BTreeSet<ObjectId> = base
        .objects()
        .keys()
        .chain(ours.objects().keys())
        .chain(theirs.objects().keys())
        .copied()
        .collect();
    let mut kept = Objects::new();
    let mut rescued = BTreeSet::new();
    let mut dropped = Vec::new();
    for id in ids {
        let resolved = match (base.object(id), ours.object(id), theirs.object(id)) {
            // Merging toward theirs, what it changed of an object ours removed has nowhere to go.
            (Some(before), None, Some(other)) if toward && !same_content(before, other) => {
                conflicts
                    .refused
                    .get_or_insert_with(|| "something it changes was removed meanwhile".to_owned());
                None
            }
            (Some(before), None, Some(other)) => removed_or_moved(
                id,
                before,
                other,
                ours,
                theirs,
                &mut rescued,
                &mut dropped,
                &mut conflicts,
            ),
            (Some(before), Some(mine), None) => removed_or_moved(
                id,
                before,
                mine,
                theirs,
                ours,
                &mut rescued,
                &mut dropped,
                &mut conflicts,
            ),
            (before, mine, other) => {
                let kind = || {
                    [ours, theirs]
                        .iter()
                        .find_map(|side| side.kind_of(root, id))
                };
                merge_object(before, mine, other, kind, &mut conflicts)
            }
        };
        if let Some(object) = resolved {
            kept.insert(id, object);
        }
    }
    for (id, survivor) in dropped {
        let mut seen = HashSet::new();
        let mut cursor = survivor.object(id).and_then(|object| object.parent);
        while let Some(parent) = cursor {
            if !seen.insert(parent.object) {
                break;
            }
            if rescued.contains(&parent.object) {
                if let Some(object) = survivor.object(id) {
                    kept.insert(id, object.clone());
                }
                break;
            }
            cursor = survivor
                .object(parent.object)
                .and_then(|object| object.parent);
        }
    }
    if !kept.contains_key(&ObjectId::ROOT)
        && let Some(root) = ours.object(ObjectId::ROOT)
    {
        kept.insert(ObjectId::ROOT, root.clone());
    }
    rehome(root, &mut kept, [base, ours, theirs], &mut conflicts);
    restore_ancestors(root, &mut kept, [ours, theirs, base], &mut conflicts);
    let mut merged = Tree::from_objects(kept);
    rebuild_lists(root, &mut merged, base, ours, theirs, &mut conflicts);
    // Moves each side could make may nest too deep together.
    conflicts.count += merged.lift(root);
    merged.drop_filled(root);
    // Its sequences keep ours's identities where the merge left them as they were (`spliced`):
    // an edit made on ours and applied after the merge still lands.
    (merged, conflicts)
}

#[allow(clippy::too_many_arguments)]
fn removed_or_moved<'a>(
    id: ObjectId,
    before: &Object,
    survivor: &Object,
    remover: &Tree,
    keeper: &'a Tree,
    rescued: &mut BTreeSet<ObjectId>,
    dropped: &mut Vec<(ObjectId, &'a Tree)>,
    conflicts: &mut Conflicts,
) -> Option<Object> {
    if same_content(before, survivor) {
        dropped.push((id, keeper));
        return None;
    }
    conflicts.count += 1;
    let moved_out = survivor.parent != before.parent
        && before
            .parent
            .is_some_and(|parent| !remover.contains(parent.object));
    if moved_out {
        rescued.insert(id);
        return Some(survivor.clone());
    }
    dropped.push((id, keeper));
    None
}

fn same_content(before: &Object, after: &Object) -> bool {
    before.parent == after.parent
        && before.kept == after.kept
        && before.fields.len() == after.fields.len()
        && before
            .fields
            .iter()
            .zip(after.fields.iter())
            .all(|(before, after)| match (before, after) {
                (Value::List(_), Value::List(_)) => true,
                _ => before == after,
            })
}

fn merge_object(
    base: Option<&Object>,
    ours: Option<&Object>,
    theirs: Option<&Object>,
    kind: impl Fn() -> Option<Kind>,
    conflicts: &mut Conflicts,
) -> Option<Object> {
    if theirs == ours {
        return ours.cloned();
    }
    if ours == base {
        // Their change, made into ours field by field: our sequences keep their identities
        // (`spliced`), which the session's edits name.
        return match (base, ours, theirs) {
            (Some(base), Some(ours), Some(theirs)) => {
                Some(merge_fields(base, ours, theirs, kind, conflicts))
            }
            _ => theirs.cloned(),
        };
    }
    if theirs == base {
        return ours.cloned();
    }
    match (base, ours, theirs) {
        (Some(base), Some(ours), Some(theirs)) => {
            Some(merge_fields(base, ours, theirs, kind, conflicts))
        }
        (None, Some(ours), Some(theirs)) => Some(merge_fields(
            &blank_like(ours),
            ours,
            theirs,
            kind,
            conflicts,
        )),
        (_, Some(ours), _) => {
            conflicts.count += 1;
            Some(ours.clone())
        }
        (_, None, theirs) => {
            conflicts.count += 1;
            theirs.cloned()
        }
    }
}

fn merge_fields(
    base: &Object,
    ours: &Object,
    theirs: &Object,
    kind: impl Fn() -> Option<Kind>,
    conflicts: &mut Conflicts,
) -> Object {
    let parent = pick(&base.parent, &ours.parent, &theirs.parent, conflicts);
    let apart = ours.parent != theirs.parent || ours.parent != base.parent;
    let placed = apart
        .then(&kind)
        .flatten()
        .map(|kind| kind.placed())
        .unwrap_or_default();
    let (settled, fields) = settle_unread([base, ours, theirs], kind, conflicts);
    let kept = Kept { fields };
    let fields = ours.fields.mapped(|index, mine| {
        let other = theirs.fields.get(index)?;
        if placed.iter().any(|field| usize::from(*field) == index) {
            return placed_value(index, parent, [base, ours, theirs].map(Some), conflicts);
        }
        match settled.get(&index) {
            Some(Side::Ours) => None,
            // All theirs, made into ours, but for a `Latest`, whose stamps would tell.
            Some(Side::Theirs) => match other {
                Value::Latest(_) => Some(other.clone()),
                _ => merge_value(mine, mine, other, conflicts),
            },
            None if base.fields.same_at(index, &theirs.fields) => None,
            None => merge_value(base.fields.get(index)?, mine, other, conflicts),
        }
    });
    Object {
        parent,
        fields,
        kept,
    }
}

/// The value of a `Placed` field at `index` of an object that ends up in the list at `parent`, of
/// its `versions` (base, ours, theirs) that have it there, if any does.
fn placed_value(
    index: usize,
    parent: Option<Place>,
    versions: [Option<&Object>; 3],
    conflicts: &mut Conflicts,
) -> Option<Value> {
    let value = |version: Option<&Object>| version?.fields.get(index).cloned();
    let there = |version: Option<&Object>| version.is_some_and(|held| held.parent == parent);
    let [base, ours, theirs] = versions;
    match (there(ours), there(theirs)) {
        (true, true) => match there(base) {
            true => Some(pick(&value(base), &value(ours), &value(theirs), conflicts)?),
            false if value(ours) == value(theirs) => value(ours),
            false => conflicts.settle(&value(ours), &value(theirs)).clone(),
        },
        (true, false) | (false, true) => {
            let (taken, left) = match there(ours) {
                true => (ours, theirs),
                false => (theirs, ours),
            };
            // A change of it in the list the other side took the object out of goes.
            let stayed = left
                .zip(base)
                .is_some_and(|(left, base)| left.parent == base.parent);
            if stayed && value(left) != value(base) {
                conflicts.count += 1;
            }
            value(taken)
        }
        (false, false) => there(base).then(|| value(base)).flatten(),
    }
}

/// Gives `object`, put in a list neither side chose for it, the `Placed` values its `versions`
/// (base, ours, theirs) have there.
fn place_again(
    kind: Option<Kind>,
    object: &mut Object,
    versions: [Option<&Object>; 3],
    conflicts: &mut Conflicts,
) {
    for field in kind.map(|kind| kind.placed()).unwrap_or_default() {
        let index = usize::from(field);
        if let Some(value) = placed_value(index, object.parent, versions, conflicts) {
            object.fields.set(index, value);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Ours,
    Theirs,
}

/// What the merge keeps for not reading it, and whose each field is, by its place, that `ours` and
/// `theirs` keep differently: its value and what is kept of it are one, taken whole from either
/// side.
fn settle_unread(
    [base, ours, theirs]: [&Object; 3],
    kind: impl Fn() -> Option<Kind>,
    conflicts: &mut Conflicts,
) -> (BTreeMap<usize, Side>, BTreeMap<u32, KeptField>) {
    let mut settled = BTreeMap::new();
    let sides = [base, ours, theirs].map(|side| &side.kept.fields);
    if ours.kept == theirs.kept {
        return (settled, ours.kept.fields.clone());
    }
    let kind = kind();
    let ids: BTreeSet<u32> = sides.iter().flat_map(|kept| kept.keys().copied()).collect();
    let mut kept = BTreeMap::new();
    for id in ids {
        let [before, mine, other] = sides.map(|kept| kept.get(&id));
        let place = kind.as_ref().and_then(|kind| {
            let mut properties = kind.properties.iter();
            properties.position(|property| property.id == id)
        });
        let taken = match place {
            Some(_) if mine == other => mine,
            Some(place) => {
                let mine = (ours.fields.get(place), mine);
                let other = (theirs.fields.get(place), other);
                let before = (base.fields.get(place), before);
                let side = match pick(&before, &mine, &other, conflicts) == other {
                    true => Side::Theirs,
                    false => Side::Ours,
                };
                settled.insert(place, side);
                match side {
                    Side::Ours => mine.1,
                    Side::Theirs => other.1,
                }
            }
            None => merge_entry(before, mine, other, conflicts),
        };
        if let Some(field) = taken {
            kept.insert(id, field.clone());
        }
    }
    (settled, kept)
}

/// `mine` with what both sides made of `before`, but for a list, which `rebuild_lists` merges.
fn merge_value(
    before: &Value,
    mine: &Value,
    other: &Value,
    conflicts: &mut Conflicts,
) -> Option<Value> {
    Some(match (before, mine, other) {
        (Value::Count(before), Value::Count(mine), Value::Count(other)) => Value::Count(
            before
                .saturating_add(mine.saturating_sub(*before))
                .saturating_add(other.saturating_sub(*before)),
        ),
        (Value::Register(_), Value::Register(_), Value::Register(_)) => {
            pick(before, mine, other, conflicts)
        }
        (Value::Map(before), Value::Map(mine), Value::Map(other)) => {
            Value::Map(merge_entries(before, mine, other, conflicts))
        }
        (Value::Grid(before), Value::Grid(mine), Value::Grid(other)) => {
            Value::Grid(crate::Cells::merge(before, mine, other, conflicts))
        }
        (Value::Latest(before), Value::Latest(mine), Value::Latest(other)) => {
            Value::Latest(match conflicts.toward {
                true => crate::latest::merged_toward(before, mine, other),
                false => crate::latest::merge(mine, other),
            })
        }
        (Value::Text(before), Value::Text(mine), Value::Text(other)) => {
            Value::Text(Box::new(merge_text(before, mine, other, conflicts)))
        }
        (Value::Rich(before), Value::Rich(mine), Value::Rich(other)) => {
            Value::Rich(Box::new(merge_rich(before, mine, other, conflicts)))
        }
        (Value::Series(before), Value::Series(mine), Value::Series(other)) => {
            Value::Series(Box::new(merge_series(before, mine, other, conflicts)))
        }
        _ => return None,
    })
}

/// The client a merge's own insertions are made under (`spliced`): one of its own for each
/// pair of sides, derived from both, so two merges made apart (on two devices, of different
/// sides) name what they insert apart, and an edit made on one's merge names nothing in the
/// other's rather than the wrong item. Its top bit is set, which no session numbers a
/// participant with (as a replica's own before it joins), and it is never `u64::MAX`, the
/// stand-in that holds a joining replica's lease.
fn merge_client<U: AsRef<[u8]>>(ours: &[U], merged: &[U]) -> u64 {
    let mut bytes = Vec::new();
    for side in [ours, merged] {
        bytes.extend_from_slice(&(side.len() as u64).to_le_bytes());
        for unit in side.iter().map(AsRef::as_ref) {
            bytes.extend_from_slice(&(unit.len() as u64).to_le_bytes());
            bytes.extend_from_slice(unit);
        }
    }
    let hash = be_lib_parts::Hash::of(&bytes);
    let mut first = [0; 8];
    first.copy_from_slice(&hash.as_bytes()[..8]);
    let client = u64::from_le_bytes(first) | 1 << 63;
    match client {
        u64::MAX => u64::MAX - 1,
        client => client,
    }
}

/// `ours` made into `merged` by splicing in only where they differ, compared a unit (a line, an
/// entry) at a time: what they share keeps its identities in `ours`, which the session's edits
/// name, so an edit made on it before the merge, applied after, still lands. Rebuilt from its
/// items instead, every item would be new, and such an edit would apply as nothing.
fn spliced<T: Clone, U: AsRef<[u8]> + Eq + std::hash::Hash>(
    ours: &Sequence<T>,
    ours_units: &[U],
    merged_units: &[U],
    length: impl Fn(&U) -> usize,
    items: impl Fn(&[U]) -> Vec<T>,
) -> Sequence<T> {
    let client = merge_client(ours_units, merged_units);
    let mut starts = Vec::with_capacity(ours_units.len() + 1);
    let mut at = 0;
    for unit in ours_units {
        starts.push(at);
        at += length(unit);
    }
    starts.push(at);
    let mut sequence = ours.clone();
    // From the end, so the regions before each keep their places.
    for (old, new) in changed_regions(ours_units, merged_units).into_iter().rev() {
        let range = starts[old.start]..starts[old.end];
        let replacement = items(&merged_units[new]);
        let operation = match replacement.is_empty() {
            true => sequence.delete(range),
            false => sequence.replace(client, range, replacement),
        };
        if let Some(operation) = operation {
            sequence.apply(&operation);
        }
    }
    sequence
}

fn merge_series(
    base: &Sequence<Encoded>,
    ours: &Sequence<Encoded>,
    theirs: &Sequence<Encoded>,
    conflicts: &mut Conflicts,
) -> Sequence<Encoded> {
    let (base, mine, theirs) = (base.items(), ours.items(), theirs.items());
    let merged = match mine.len() > base.len()
        && theirs.len() > base.len()
        && mine.starts_with(&base)
        && theirs.starts_with(&base)
    {
        true => {
            let mut merged = mine.clone();
            merged.extend_from_slice(&theirs[base.len()..]);
            merged
        }
        false => pick(&base, &mine, &theirs, conflicts),
    };
    spliced(ours, &mine, &merged, |_| 1, <[Encoded]>::to_vec)
}

fn merge_text(
    base: &Sequence<u8>,
    ours: &Sequence<u8>,
    theirs: &Sequence<u8>,
    conflicts: &mut Conflicts,
) -> Sequence<u8> {
    if conflicts.toward {
        // By line, then a character at a time only within the lines both changed: what is
        // compared character by character stays as small as what both sides changed.
        let ours_lines = split_lines(&ours.items());
        let outcome = merge_lines(&base.items(), &ours.items(), &theirs.items());
        let merged = merged_toward_lines(&outcome, both_changed_lines);
        let merged = merged.unwrap_or_else(|| {
            conflicts.refused.get_or_insert_with(|| {
                "it and what was written since change the same long line".to_owned()
            });
            split_lines(&theirs.items())
        });
        return spliced(ours, &ours_lines, &merged, Vec::len, join_lines);
    }
    let outcome = merge_lines(&base.items(), &ours.items(), &theirs.items());
    let merged = match outcome.is_clean() {
        true => outcome.merged,
        false => {
            conflicts.count += outcome.conflicts.len();
            split_lines(&render_conflicts(&outcome, "local", "remote"))
        }
    };
    spliced(
        ours,
        &split_lines(&ours.items()),
        &merged,
        Vec::len,
        join_lines,
    )
}

/// Lines both sides changed, merged toward theirs: both where both only added; line by line
/// where each changed its lines in place, so a long line only one side changed is taken whole;
/// else a character at a time. None where a line both changed is past `CHARACTER_MERGE_BYTES`.
fn both_changed_lines(
    base: &[Vec<u8>],
    ours: &[Vec<u8>],
    theirs: &[Vec<u8>],
) -> Option<Vec<Vec<u8>>> {
    if base.is_empty() {
        return Some(both_added(ours, theirs));
    }
    if base.len() > 1 && ours.len() == base.len() && theirs.len() == base.len() {
        let mut merged = Vec::new();
        for ((before, mine), other) in base.iter().zip(ours).zip(theirs) {
            match (mine == before, other == before) {
                (true, _) => merged.push(other.clone()),
                (false, true) => merged.push(mine.clone()),
                (false, false) => merged.extend(both_changed_lines(
                    std::slice::from_ref(before),
                    std::slice::from_ref(mine),
                    std::slice::from_ref(other),
                )?),
            }
        }
        return Some(merged);
    }
    let (base, ours, theirs) = (join_lines(base), join_lines(ours), join_lines(theirs));
    match too_long(&base, &ours, &theirs) {
        true => None,
        false => Some(split_lines(&merged_characters(&base, &ours, &theirs))),
    }
}

/// The most bytes a side of the lines both sides changed may hold for them to be merged a
/// character at a time: past it what the two share is not all found, so larger lines refuse the
/// merge (`Conflicts::refused`) rather than lose what ours wrote there.
const CHARACTER_MERGE_BYTES: usize = be_lib_diff::COMPARED_WHOLE;

/// Whether lines both sides changed are past `CHARACTER_MERGE_BYTES`.
fn too_long(base: &[u8], ours: &[u8], theirs: &[u8]) -> bool {
    base.len().max(ours.len()).max(theirs.len()) > CHARACTER_MERGE_BYTES
}

/// Lines both sides changed, merged a character at a time: theirs where both changed the same
/// characters, both where both only added. Never past `CHARACTER_MERGE_BYTES` (`too_long`).
fn merged_characters(base: &[u8], ours: &[u8], theirs: &[u8]) -> Vec<u8> {
    debug_assert!(
        !too_long(base, ours, theirs),
        "merged a character at a time"
    );
    let outcome = merge_slices(&characters(base), &characters(ours), &characters(theirs));
    join_lines(&theirs_where_both_changed(&outcome))
}

/// A line of a text merged by line: its bytes, and whether they end it.
trait Line: Clone + Eq + std::hash::Hash {
    /// Ends it with a newline unless it already ends with one.
    fn end(&mut self);
}

impl Line for Vec<u8> {
    fn end(&mut self) {
        if !self.ends_with(b"\n") {
            self.push(b'\n');
        }
    }
}

impl Line for RichLine {
    fn end(&mut self) {
        self.bytes.end();
    }
}

/// A line merge toward theirs: each region both sides changed resolved by `lines_apart`, and
/// what still overlaps in it by `both_changed(base, ours, theirs)`. None where that refuses.
fn merged_toward_lines<L: Line>(
    outcome: &be_block_commit::MergeOutcome<L>,
    mut both_changed: impl FnMut(&[L], &[L], &[L]) -> Option<Vec<L>>,
) -> Option<Vec<L>> {
    let mut merged = Vec::new();
    let mut cursor = 0;
    for conflict in &outcome.conflicts {
        merged.extend_from_slice(&outcome.merged[cursor..conflict.at]);
        merged.extend(lines_apart(
            &conflict.base,
            &conflict.ours,
            &conflict.theirs,
            &mut both_changed,
        )?);
        cursor = conflict.at + conflict.ours.len();
    }
    merged.extend_from_slice(&outcome.merged[cursor..]);
    Some(merged)
}

/// A region of lines both sides changed: the base with each side's changes in it where they
/// change lines of their own, and each cluster of changes that overlap (change the same lines,
/// or both insert at one) resolved by `both_changed(base, ours, theirs)` over the lines it spans. Every
/// line but the last ends with a newline, so a line one side left last and unended does not
/// join a line the other put after it. None where `both_changed` refuses.
fn lines_apart<L: Line>(
    base: &[L],
    ours: &[L],
    theirs: &[L],
    both_changed: &mut impl FnMut(&[L], &[L], &[L]) -> Option<Vec<L>>,
) -> Option<Vec<L>> {
    // Each change: the base lines it replaces, the lines it puts there, and whether it is ours.
    let mut changes: Vec<(std::ops::Range<usize>, &[L], bool)> = Vec::new();
    for (lines, mine) in [(ours, true), (theirs, false)] {
        for (old, new) in changed_regions(base, lines) {
            changes.push((old, &lines[new], mine));
        }
    }
    changes.sort_by_key(|(old, _, _)| (old.start, old.end));
    // Clusters of changes that overlap, or that both insert at one line: an insertion at a
    // line the other side changed goes before the change. Sorted, each change joins the
    // cluster before it if it starts before the furthest that one ends.
    let mut clusters: Vec<Vec<(std::ops::Range<usize>, &[L], bool)>> = Vec::new();
    let mut furthest = 0;
    for change in changes {
        let old = &change.0;
        let joins = clusters.last().is_some_and(|cluster| {
            old.start < furthest
                || cluster.last().is_some_and(|(last, _, _)| {
                    last.is_empty() && old.is_empty() && last.start == old.start
                })
        });
        furthest = match joins {
            true => furthest.max(old.end),
            false => old.end,
        };
        match (joins, clusters.last_mut()) {
            (true, Some(cluster)) => cluster.push(change),
            _ => clusters.push(vec![change]),
        }
    }
    let mut merged = Vec::new();
    let mut at = 0;
    for cluster in clusters {
        let start = cluster[0].0.start;
        let end = cluster
            .iter()
            .map(|(old, _, _)| old.end)
            .max()
            .unwrap_or(start);
        merged.extend_from_slice(&base[at..start]);
        // One side's version of the cluster's base lines.
        let side = |mine: bool| {
            let mut lines = Vec::new();
            let mut from = start;
            for (old, new, _) in cluster.iter().filter(|(_, _, of)| *of == mine) {
                lines.extend_from_slice(&base[from..old.start]);
                lines.extend_from_slice(new);
                from = old.end;
            }
            lines.extend_from_slice(&base[from..end]);
            lines
        };
        match cluster.iter().any(|(_, _, mine)| *mine) && cluster.iter().any(|(_, _, mine)| !mine) {
            true => merged.extend(both_changed(&base[start..end], &side(true), &side(false))?),
            false => merged.extend(side(cluster[0].2)),
        }
        at = end;
    }
    merged.extend_from_slice(&base[at..]);
    let last = merged.len().saturating_sub(1);
    for line in &mut merged[..last] {
        line.end();
    }
    Some(merged)
}

/// What both sides added at one place, as lines: ours, then what of theirs ours does not
/// already begin or end with.
fn both_added<L: Line>(ours: &[L], theirs: &[L]) -> Vec<L> {
    let (start, end) = shared_ends(ours, theirs);
    let mut lines = ours.to_vec();
    let at = ours.len() - end;
    lines.splice(at..at, theirs[start..theirs.len() - end].iter().cloned());
    lines
}

/// How many units `one` and `other` share at their start, and then at their end.
fn shared_ends<T: PartialEq>(one: &[T], other: &[T]) -> (usize, usize) {
    let start = one
        .iter()
        .zip(other)
        .take_while(|(one, other)| one == other)
        .count();
    let end = one[start..]
        .iter()
        .rev()
        .zip(other[start..].iter().rev())
        .take_while(|(one, other)| one == other)
        .count();
    (start, end)
}

/// `bytes` a character at a time, each byte of what is not UTF-8 alone.
fn characters(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut units = Vec::new();
    for chunk in bytes.utf8_chunks() {
        let mut buffer = [0; 4];
        units.extend(
            chunk
                .valid()
                .chars()
                .map(|character| character.encode_utf8(&mut buffer).as_bytes().to_vec()),
        );
        units.extend(chunk.invalid().iter().map(|byte| vec![*byte]));
    }
    units
}

/// A merge's units with theirs wherever both sides changed the same ones; where both only added
/// at the same place (nothing of the base between), ours and then theirs, so nothing either
/// added is lost.
fn theirs_where_both_changed<T: Clone + PartialEq>(
    outcome: &be_block_commit::MergeOutcome<T>,
) -> Vec<T> {
    let mut merged = Vec::new();
    let mut cursor = 0;
    for conflict in &outcome.conflicts {
        merged.extend_from_slice(&outcome.merged[cursor..conflict.at]);
        match conflict.base.is_empty() {
            // Both only added here: ours, then what of theirs ours does not already hold at
            // either end, so an addition one side made of the other's is not doubled.
            true => {
                let (start, end) = shared_ends(&conflict.ours, &conflict.theirs);
                let at = merged.len() + conflict.ours.len() - end;
                merged.extend_from_slice(&conflict.ours);
                let added = &conflict.theirs[start..conflict.theirs.len() - end];
                merged.splice(at..at, added.iter().cloned());
            }
            false => merged.extend_from_slice(&conflict.theirs),
        }
        cursor = conflict.at + conflict.ours.len();
    }
    merged.extend_from_slice(&outcome.merged[cursor..]);
    merged
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct RichLine {
    bytes: Vec<u8>,
    marks: Vec<u8>,
}

impl RichLine {
    fn new(bytes: &[u8], seeds: Vec<Seed>) -> Self {
        Self {
            bytes: bytes.to_vec(),
            marks: be_wasm_schema::encode(&seeds).expect(crate::stored::ENCODES),
        }
    }

    fn seeds(&self) -> Vec<Seed> {
        be_wasm_schema::decode(&self.marks).unwrap_or_default()
    }
}

fn rich_lines(rich: &Rich) -> Vec<RichLine> {
    let bytes = rich.text.items();
    let seeds = rich.seeds();
    let mut lines = Vec::new();
    let mut start = 0;
    loop {
        let terminator = bytes[start..]
            .iter()
            .position(|byte| *byte == b'\n')
            .map(|at| start + at);
        let end = terminator.map_or(bytes.len(), |at| at + 1);
        let last = terminator.unwrap_or(bytes.len());
        let within: Vec<Seed> = seeds
            .iter()
            .filter_map(|seed| {
                let range = match seed.scope {
                    Scope::Inline => {
                        let range = seed.range.start.max(start)..seed.range.end.min(end);
                        (range.start < range.end).then(|| range.start - start..range.end - start)?
                    }
                    Scope::Block => (seed.range.start <= last && start <= seed.range.end)
                        .then_some(0..last - start)?,
                };
                Some(Seed {
                    range,
                    ..seed.clone()
                })
            })
            .collect();
        lines.push(RichLine::new(&bytes[start..end], within));
        match terminator {
            Some(_) => start = end,
            None => break,
        }
    }
    lines
}

fn join_rich(lines: &[RichLine]) -> Rich {
    let mut bytes = Vec::new();
    let mut seeds = Vec::new();
    for line in lines {
        let start = bytes.len();
        seeds.extend(line.seeds().into_iter().map(|seed| Seed {
            range: seed.range.start + start..seed.range.end + start,
            ..seed
        }));
        bytes.extend_from_slice(&line.bytes);
    }
    Rich::load(bytes, &seeds)
}

/// `merged`'s lines as `ours`'s text made into them by splicing (`spliced`), formatted as
/// `merged` is.
fn spliced_rich(ours: &Rich, ours_lines: &[RichLine], merged: &[RichLine]) -> Rich {
    // Unchanged, it keeps its marks as they are, ids and all.
    if ours_lines == merged {
        return ours.clone();
    }
    let text = spliced(
        &ours.text,
        &rich_lines_bytes(ours_lines),
        &rich_lines_bytes(merged),
        Vec::len,
        join_lines,
    );
    let marks = be_lib_sequence::marks::Marks::loaded(&text, &join_rich(merged).seeds());
    Rich { text, marks }
}

fn rich_lines_bytes(lines: &[RichLine]) -> Vec<Vec<u8>> {
    lines.iter().map(|line| line.bytes.clone()).collect()
}

fn merge_rich(base: &Rich, ours: &Rich, theirs: &Rich, conflicts: &mut Conflicts) -> Rich {
    let ours_lines = rich_lines(ours);
    let outcome = merge_slices(&rich_lines(base), &ours_lines, &rich_lines(theirs));
    if outcome.is_clean() {
        return spliced_rich(ours, &ours_lines, &outcome.merged);
    }
    if conflicts.toward {
        // Lines each side changed of its own both stand; where both changed the same lines,
        // theirs, and where both only added at one place, both.
        let merged = merged_toward_lines(&outcome, |before, mine, other| {
            // A rich text's lines end with one that may be empty: added to, it is only added to.
            Some(match before.iter().all(|line| line.bytes.is_empty()) {
                true => both_added(mine, other),
                false => other.to_vec(),
            })
        });
        return spliced_rich(ours, &ours_lines, &merged.expect("never refused"));
    }
    conflicts.count += outcome.conflicts.len();
    let ended = |lines: &[RichLine]| {
        let mut lines = lines.to_vec();
        if let Some(last) = lines.last_mut()
            && !last.bytes.ends_with(b"\n")
        {
            last.bytes.push(b'\n');
        }
        lines
    };
    let mut rendered = Vec::new();
    let mut cursor = 0;
    for conflict in &outcome.conflicts {
        rendered.extend_from_slice(&outcome.merged[cursor..conflict.at]);
        rendered.push(RichLine::new(b"<<<<<<< local\n", Vec::new()));
        rendered.extend(ended(&conflict.ours));
        rendered.push(RichLine::new(b"=======\n", Vec::new()));
        rendered.extend(ended(&conflict.theirs));
        rendered.push(RichLine::new(b">>>>>>> remote\n", Vec::new()));
        cursor = conflict.at + conflict.ours.len();
    }
    rendered.extend_from_slice(&outcome.merged[cursor..]);
    spliced_rich(ours, &ours_lines, &rendered)
}

fn blank_like(object: &Object) -> Object {
    Object {
        parent: None,
        fields: object.fields.mapped(|_, value| {
            Some(match value {
                Value::Register(_) => Value::Register(Encoded::default()),
                Value::Count(_) => Value::Count(0),
                Value::List(_) => Value::List(Box::new(Items::default())),
                Value::Map(_) => Value::Map(BTreeMap::new()),
                Value::Grid(cells) => Value::Grid(cells.emptied()),
                Value::Latest(_) => Value::Latest(BTreeMap::new()),
                Value::Text(_) => Value::Text(Box::new(Sequence::default())),
                Value::Rich(_) => Value::Rich(Box::new(Rich::default())),
                Value::Series(_) => Value::Series(Box::new(Sequence::default())),
            })
        }),
        kept: Kept::default(),
    }
}

fn merge_entries<K: Clone + Ord, V: Clone + PartialEq>(
    base: &BTreeMap<K, V>,
    ours: &BTreeMap<K, V>,
    theirs: &BTreeMap<K, V>,
    conflicts: &mut Conflicts,
) -> BTreeMap<K, V> {
    let keys: BTreeSet<&K> = base
        .keys()
        .chain(ours.keys())
        .chain(theirs.keys())
        .collect();
    keys.into_iter()
        .filter_map(|key| {
            let picked = merge_entry(base.get(key), ours.get(key), theirs.get(key), conflicts);
            picked.map(|value| (key.clone(), value.clone()))
        })
        .collect()
}

fn merge_entry<'a, V: PartialEq>(
    before: Option<&'a V>,
    mine: Option<&'a V>,
    other: Option<&'a V>,
    conflicts: &mut Conflicts,
) -> Option<&'a V> {
    match (before, mine, other) {
        (Some(_), None, Some(changed)) | (Some(_), Some(changed), None)
            if before != Some(changed) =>
        {
            *conflicts.settle(&None, &other)
        }
        _ => pick(&before, &mine, &other, conflicts),
    }
}

fn pick<T: Clone + PartialEq>(base: &T, ours: &T, theirs: &T, conflicts: &mut Conflicts) -> T {
    if ours == base {
        theirs.clone()
    } else if theirs == base || theirs == ours {
        ours.clone()
    } else {
        conflicts.settle(ours, theirs).clone()
    }
}

fn restore_ancestors(
    root: fn() -> Kind,
    kept: &mut Objects,
    versions: [&Tree; 3],
    conflicts: &mut Conflicts,
) {
    let ids: Vec<ObjectId> = kept.keys().copied().collect();
    for id in ids {
        let mut seen = HashSet::new();
        let mut cursor = id;
        loop {
            if !seen.insert(cursor) {
                let fallback = versions
                    .iter()
                    .rev()
                    .find_map(|version| version.object(id))
                    .and_then(|object| object.parent);
                conflicts.count += 1;
                if let Some(object) = kept.get_mut(&id) {
                    object.parent = fallback;
                    let kind = versions.iter().find_map(|side| side.kind_of(root, id));
                    let [ours, theirs, base] = versions.map(|side| side.object(id));
                    place_again(kind, object, [base, ours, theirs], conflicts);
                }
                break;
            }
            let Some(parent) = kept.get(&cursor).and_then(|object| object.parent) else {
                break;
            };
            if !kept.contains_key(&parent.object) {
                let Some(restored) = versions
                    .iter()
                    .find_map(|version| version.object(parent.object))
                else {
                    kept.remove(&id);
                    break;
                };
                kept.insert(parent.object, restored.clone());
                conflicts.count += 1;
            }
            cursor = parent.object;
        }
    }
    let orphans: Vec<ObjectId> = kept
        .iter()
        .filter(|(id, object)| **id != ObjectId::ROOT && object.parent.is_none())
        .map(|(id, _)| *id)
        .collect();
    for id in orphans {
        kept.remove(&id);
    }
}

fn rehome(
    root: fn() -> Kind,
    kept: &mut Objects,
    [base, ours, theirs]: [&Tree; 3],
    conflicts: &mut Conflicts,
) {
    let versions = [ours, theirs, base];
    let ids: Vec<ObjectId> = kept.keys().copied().collect();
    for id in ids {
        let Some(parent) = kept.get(&id).and_then(|object| object.parent) else {
            continue;
        };
        if kept.contains_key(&parent.object) {
            continue;
        }
        let Some(before) = base.object(id) else {
            continue;
        };
        let kind = || versions.iter().find_map(|side| side.kind_of(root, id));
        let home = before.parent.filter(|home| holds_list(kept, *home));
        let home = home.or_else(|| {
            // Its place would mean nothing beside: what it went into is brought back instead
            // (`restore_ancestors`).
            let placed = kind().is_some_and(|kind| !kind.placed().is_empty());
            (!placed).then(|| sibling_list(kept, versions, parent))?
        });
        if let (Some(home), Some(object)) = (home, kept.get_mut(&id)) {
            object.parent = Some(home);
            conflicts.count += 1;
            let sides = [base, ours, theirs].map(|side| side.object(id));
            place_again(kind(), object, sides, conflicts);
        }
    }
}

fn holds_list(kept: &Objects, place: Place) -> bool {
    kept.get(&place.object)
        .and_then(|object| object.fields.get(usize::from(place.field)))
        .is_some_and(|value| matches!(value, Value::List(_)))
}

fn sibling_list(kept: &Objects, versions: [&Tree; 3], removed: Place) -> Option<Place> {
    let outer = versions
        .iter()
        .find_map(|version| version.object(removed.object))
        .and_then(|object| object.parent)?;
    let Some(Value::List(siblings)) = kept
        .get(&outer.object)?
        .fields
        .get(usize::from(outer.field))
    else {
        return None;
    };
    siblings
        .iter()
        .map(|sibling| Place {
            object: *sibling,
            field: removed.field,
        })
        .find(|place| holds_list(kept, *place))
}

fn rebuild_lists(
    root: fn() -> Kind,
    merged: &mut Tree,
    base: &Tree,
    ours: &Tree,
    theirs: &Tree,
    conflicts: &mut Conflicts,
) {
    let children = merged.children_by_place();
    let mut places: Vec<Place> = Vec::new();
    for (id, object) in merged.objects() {
        for (index, value) in object.fields.iter().enumerate() {
            if let (Value::List(_), Ok(field)) = (value, u16::try_from(index)) {
                places.push(Place { object: *id, field });
            }
        }
    }
    for place in places {
        let (before, mine, other) = (
            base.list_ids(place),
            ours.list_ids(place),
            theirs.list_ids(place),
        );
        let order = match merged.merges_appends(root, place) {
            true => append_order(&before, &mine, &other, conflicts),
            false => merge_order(&before, &mine, &other, conflicts),
        };
        let belongs: BTreeSet<ObjectId> = children
            .get(&place)
            .map(|ids| ids.iter().copied().collect())
            .unwrap_or_default();
        let mut placed = BTreeSet::new();
        let mut items: Vec<ObjectId> = order
            .into_iter()
            .filter(|id| belongs.contains(id) && placed.insert(*id))
            .collect();
        let missing: Vec<ObjectId> = mine
            .iter()
            .chain(&other)
            .chain(&before)
            .chain(&belongs)
            .filter(|id| belongs.contains(id) && placed.insert(**id))
            .copied()
            .collect();
        for id in missing {
            let seen = [&mine, &other, &before]
                .into_iter()
                .find(|version| version.contains(&id));
            let index = seen.map_or(items.len(), |version| {
                after_placed(&items, version, id, |_| true)
            });
            items.insert(index, id);
        }
        merged.set_list(place, items);
    }
}

fn merge_order(
    before: &[ObjectId],
    mine: &[ObjectId],
    other: &[ObjectId],
    conflicts: &mut Conflicts,
) -> Vec<ObjectId> {
    let moved_mine = moved(before, mine);
    let moved_other = moved(before, other);
    let still = |ids: &[ObjectId]| -> Vec<ObjectId> {
        ids.iter()
            .filter(|id| !moved_mine.contains(id) && !moved_other.contains(id))
            .copied()
            .collect()
    };
    let outcome = merge_slices(&still(before), &still(mine), &still(other));
    let mut order = outcome.merged;
    for conflict in outcome.conflicts.iter().rev() {
        let after_ours = conflict.at + conflict.ours.len();
        let only_theirs = conflict
            .theirs
            .iter()
            .filter(|id| !conflict.ours.contains(id))
            .copied();
        order.splice(after_ours..after_ours, only_theirs);
    }
    // An item both moved goes where ours put it, or, merging toward theirs, where theirs did.
    let toward = conflicts.toward;
    for id in mine.iter().filter(|id| moved_mine.contains(id)) {
        if moved_other.contains(id) {
            if predecessor(mine, *id) != predecessor(other, *id) {
                conflicts.count += 1;
            }
            if toward {
                continue;
            }
        }
        let index = after_placed(&order, mine, *id, |_| true);
        order.insert(index, *id);
    }
    for id in other
        .iter()
        .filter(|id| moved_other.contains(id) && (toward || !moved_mine.contains(id)))
    {
        // Merging toward theirs, an item both moved is where theirs put it, so it anchors those
        // after it as theirs has them.
        let index = after_placed(&order, other, *id, |sibling| {
            !moved_mine.contains(sibling) || (toward && moved_other.contains(sibling))
        });
        order.insert(index, *id);
    }
    order
}

/// A `merge_appends` list's order, published first: what theirs holds (the published head, in
/// every merge a replica or `be sync` makes) keeps its place, merged with what ours changed of
/// the base, and the items only ours added come after all of it, in our order.
fn append_order(
    before: &[ObjectId],
    mine: &[ObjectId],
    other: &[ObjectId],
    conflicts: &mut Conflicts,
) -> Vec<ObjectId> {
    let based: HashSet<ObjectId> = before.iter().copied().collect();
    let in_base = |ids: &[ObjectId]| -> Vec<ObjectId> {
        ids.iter()
            .filter(|id| based.contains(id))
            .copied()
            .collect()
    };
    let mut order = merge_order(before, &in_base(mine), other, conflicts);
    let mut placed: HashSet<ObjectId> = order.iter().copied().collect();
    for id in mine {
        if placed.insert(*id) {
            order.push(*id);
        }
    }
    order
}

fn predecessor(items: &[ObjectId], id: ObjectId) -> Option<ObjectId> {
    let index = items.iter().position(|held| *held == id)?;
    index.checked_sub(1).map(|before| items[before])
}

fn after_placed(
    placed: &[ObjectId],
    version: &[ObjectId],
    id: ObjectId,
    usable: impl Fn(&ObjectId) -> bool,
) -> usize {
    let Some(at) = version.iter().position(|held| *held == id) else {
        return placed.len();
    };
    version[..at]
        .iter()
        .rev()
        .filter(|sibling| usable(sibling))
        .find_map(|sibling| placed.iter().position(|held| held == sibling))
        .map_or(0, |index| index + 1)
}

fn moved(before: &[ObjectId], after: &[ObjectId]) -> HashSet<ObjectId> {
    let positions: BTreeMap<ObjectId, usize> = before
        .iter()
        .enumerate()
        .map(|(index, id)| (*id, index))
        .collect();
    let kept: Vec<(ObjectId, usize)> = after
        .iter()
        .filter_map(|id| positions.get(id).map(|index| (*id, *index)))
        .collect();
    let mut tails: Vec<usize> = Vec::new();
    let mut previous: Vec<Option<usize>> = vec![None; kept.len()];
    for (at, (_, index)) in kept.iter().enumerate() {
        let length = tails.partition_point(|tail| kept[*tail].1 < *index);
        if length > 0 {
            previous[at] = Some(tails[length - 1]);
        }
        if length == tails.len() {
            tails.push(at);
        } else {
            tails[length] = at;
        }
    }
    let mut stable = HashSet::new();
    let mut cursor = tails.last().copied();
    while let Some(at) = cursor {
        stable.insert(kept[at].0);
        cursor = previous[at];
    }
    kept.into_iter()
        .map(|(id, _)| id)
        .filter(|id| !stable.contains(id))
        .collect()
}
