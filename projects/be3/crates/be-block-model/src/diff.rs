//! The changes that make one document into another (`Document::changes_to`), so an edit made
//! to a whole state (a document edited as data) travels as ordinary changes: merged, rebased
//! and undone like any other.

use be_block_commit::merge::{Region, between_ends, changed_regions, moved};
use std::collections::{BTreeSet, HashMap, VecDeque};

use crate::grid::{Cells, Paint};
use crate::latest::Stamped;
use crate::marks::{Expand, Marks, Name, Rich, Scope, Value as MarkValue};
use crate::{
    Anchor, Change, Document, Edit, Items, Model, Object, ObjectId, Place, Sequence, Value,
    local_client,
};

/// Who makes what a document follows another with (`Document::follow`): no device, so the
/// positions it makes are none an edit made on the document before names or makes.
const FOLLOWER: u64 = u64::MAX;

impl<R: Model> Document<R> {
    /// This document made to show what `new` does by changing it (`changes_to`), so an edit made
    /// on it before still finds what it names.
    pub fn follow(&mut self, new: &Self) {
        let changes = crate::as_client(FOLLOWER, || self.changes_to(new));
        self.apply(&Edit(changes));
    }

    /// The changes that make this document into `new`: objects matched by id, each object `new`
    /// holds that this one lacks inserted, each one it lacks removed, list items moved into
    /// `new`'s order, and every other field set, added to, put, stamped, painted or spliced to
    /// what `new` holds. Applied to this document they give `new`; applied to one edited since
    /// (another device's edits rebased under them), they carry over what differs between the
    /// two, as the edit a person would have made by hand. A text, rich text or series is spliced
    /// once for each region where the two differ, so what lies between the regions is left as
    /// it is: an edit made since within it stands. A list keeps the longest run of
    /// items already in `new`'s order where they are and moves only the rest. A rich text's
    /// marks are matched by what they format (their visible range, key and value), once its text
    /// is spliced: only `new`'s positions count, never ids or positions `new` minted itself (a
    /// document loaded from bytes names its text afresh).
    pub fn changes_to(&self, new: &Self) -> Vec<Change> {
        let mut work = self.tree.clone();
        let mut changes = Vec::new();
        let mut apply = |work: &mut crate::Tree, change: Change| {
            if work.apply(R::kind, &change) {
                changes.push(change);
            }
        };

        // Lists, from the root down: each item of `new`'s list put in its place, a new object
        // inserted alone (its own lists empty, filled as the walk reaches them).
        let mut queue = VecDeque::from([ObjectId::ROOT]);
        let mut walked = BTreeSet::new();
        while let Some(id) = queue.pop_front() {
            if !walked.insert(id) {
                continue;
            }
            let Some(object) = new.tree.object(id) else {
                continue;
            };
            for (field, value) in object.fields.iter().enumerate() {
                let Value::List(wanted) = value else {
                    continue;
                };
                let place = Place {
                    object: id,
                    field: u16::try_from(field).unwrap_or(u16::MAX),
                };
                let wanted = wanted.ids();
                let stay = staying(&work, place, &wanted);
                let mut previous: Option<ObjectId> = None;
                for (at, item) in wanted.iter().copied().enumerate() {
                    let anchor = previous.map_or(Anchor::Start, Anchor::After);
                    if work.contains(item) {
                        if !stay[at] {
                            apply(
                                &mut work,
                                Change::Move {
                                    object: item,
                                    place,
                                    anchor,
                                    client: local_client(),
                                },
                            );
                        }
                    } else if let Some(made) = new.tree.object(item) {
                        apply(
                            &mut work,
                            Change::Insert {
                                place,
                                anchor,
                                client: local_client(),
                                objects: vec![(item, emptied(made, place))],
                            },
                        );
                    }
                    queue.push_back(item);
                    previous = Some(item);
                }
            }
        }
        // What `new` holds none of, from the top of each subtree that goes.
        let gone: Vec<ObjectId> = work
            .objects()
            .iter()
            .filter(|(id, object)| {
                !new.tree.contains(**id)
                    && object
                        .parent
                        .is_none_or(|parent| new.tree.contains(parent.object))
            })
            .map(|(id, _)| *id)
            .collect();
        for object in gone {
            apply(&mut work, Change::Remove { object });
        }

        // Every other field of each object both hold.
        let both: Vec<ObjectId> = new
            .tree
            .objects()
            .keys()
            .filter(|id| work.contains(**id))
            .copied()
            .collect();
        for id in both {
            let (Some(held), Some(wanted)) = (work.object(id), new.tree.object(id)) else {
                continue;
            };
            let mut made = Vec::new();
            for (field, (held, wanted)) in held.fields.iter().zip(wanted.fields.iter()).enumerate()
            {
                let field = u16::try_from(field).unwrap_or(u16::MAX);
                field_changes(id, field, held, wanted, &mut made);
            }
            for change in made {
                apply(&mut work, change);
            }
            // Marks, against the text as spliced: what `new` formats where its text now is.
            let fields = new.tree.object(id).map_or(0, |object| object.fields.len());
            for field in 0..fields {
                let Some(Value::Rich(wanted)) =
                    new.tree.object(id).and_then(|o| o.fields.get(field))
                else {
                    continue;
                };
                let field = u16::try_from(field).unwrap_or(u16::MAX);
                mark_changes(&mut work, id, field, wanted, &mut apply);
            }
        }
        debug_assert!(
            reads_alike(&work, &new.tree),
            "the changes made toward a document read as it"
        );
        changes
    }
}

/// For each of `wanted`'s items, whether it stays where it is in `place`: those of the longest
/// run already in `wanted`'s order there, so only the rest move.
fn staying(work: &crate::Tree, place: Place, wanted: &[ObjectId]) -> Vec<bool> {
    let mut stay = vec![false; wanted.len()];
    let Some(Value::List(items)) = work.value(place.object, place.field) else {
        return stay;
    };
    let held: HashMap<ObjectId, usize> = items
        .ids()
        .into_iter()
        .enumerate()
        .map(|(at, id)| (id, at))
        .collect();
    // The longest increasing run of held places, by patience: `tails[k]` the item (of `wanted`)
    // ending the best run of length k + 1 so far, `before` each one's predecessor in its run.
    let mut tails: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; wanted.len()];
    for (at, item) in wanted.iter().enumerate() {
        let Some(&place) = held.get(item) else {
            continue;
        };
        let length = tails.partition_point(|&tail| held[&wanted[tail]] < place);
        before[at] = length.checked_sub(1).map(|previous| tails[previous]);
        match tails.get_mut(length) {
            Some(tail) => *tail = at,
            None => tails.push(at),
        }
    }
    let mut at = tails.last().copied();
    while let Some(item) = at {
        stay[item] = true;
        at = before[item];
    }
    stay
}

/// Whether two trees read alike: the same objects in the same places, each field showing the
/// same (a latest map's stamps, and positions and ids within texts and marks, aside).
fn reads_alike(work: &crate::Tree, new: &crate::Tree) -> bool {
    work.objects().len() == new.objects().len()
        && new.objects().iter().all(|(id, wanted)| {
            work.object(*id).is_some_and(|held| {
                held.parent == wanted.parent
                    && held.fields.len() == wanted.fields.len()
                    && held
                        .fields
                        .iter()
                        .zip(wanted.fields.iter())
                        .all(|(held, wanted)| shows_alike(held, wanted))
            })
        })
}

fn shows_alike(held: &Value, wanted: &Value) -> bool {
    match (held, wanted) {
        (Value::List(held), Value::List(wanted)) => held.ids() == wanted.ids(),
        (Value::Text(held), Value::Text(wanted)) => held.visible() == wanted.visible(),
        (Value::Series(held), Value::Series(wanted)) => held.visible() == wanted.visible(),
        (Value::Rich(held), Value::Rich(wanted)) => {
            held.text.visible() == wanted.text.visible() && held.seeds() == wanted.seeds()
        }
        (Value::Latest(held), Value::Latest(wanted)) => {
            let value = |stamped: Option<&Stamped>| stamped.and_then(|held| held.value.clone());
            held.keys()
                .chain(wanted.keys())
                .all(|key| value(held.get(key)) == value(wanted.get(key)))
        }
        (held, wanted) => held == wanted,
    }
}

/// `object` as inserted alone into `place`: its lists empty, filled item by item after.
fn emptied(object: &Object, place: Place) -> Object {
    let fields = object.fields.mapped(|_, value| {
        matches!(value, Value::List(_))
            .then(|| Value::List(Box::new(Items::from_ids(std::iter::empty()))))
    });
    Object {
        parent: Some(place),
        fields,
        kept: object.kept.clone(),
    }
}

/// The changes that make field `field` of `object` hold `wanted` rather than `held`.
fn field_changes(
    object: ObjectId,
    field: u16,
    held: &Value,
    wanted: &Value,
    out: &mut Vec<Change>,
) {
    match (held, wanted) {
        (Value::Register(held), Value::Register(wanted)) if held != wanted => {
            out.push(Change::Set {
                object,
                field,
                value: wanted.clone(),
            });
        }
        (Value::Count(held), Value::Count(wanted)) => {
            // As many adds as the difference needs, each within what one can carry: from the
            // least count to the greatest is more than any one add.
            let mut left = i128::from(*wanted) - i128::from(*held);
            while left != 0 {
                let by = i64::try_from(left).unwrap_or(if left > 0 { i64::MAX } else { i64::MIN });
                out.push(Change::Add { object, field, by });
                left -= i128::from(by);
            }
        }
        (Value::Map(held), Value::Map(wanted)) => {
            let keys: BTreeSet<_> = held.keys().chain(wanted.keys()).collect();
            for key in keys {
                if held.get(key) != wanted.get(key) {
                    out.push(Change::Put {
                        object,
                        field,
                        key: key.clone(),
                        value: wanted.get(key).cloned(),
                    });
                }
            }
        }
        (Value::Latest(held), Value::Latest(wanted)) => {
            let keys: BTreeSet<_> = held.keys().chain(wanted.keys()).collect();
            for key in keys {
                let (before, after) = (held.get(key), wanted.get(key));
                // A key removed reads as one never written: both hold nothing.
                let value = |stamped: Option<&Stamped>| stamped.and_then(|held| held.value.clone());
                if value(before) == value(after) {
                    continue;
                }
                // A later stamp than the one held, or the write would lose to it.
                let value = value(after);
                let stamp = match (before, after) {
                    (Some(before), Some(after)) if after.stamp > before.stamp => after.stamp,
                    (Some(before), after) => before.stamp.after(
                        after.map_or(0, |after| after.stamp.time),
                        after.map(|after| after.stamp.origin).unwrap_or_default(),
                    ),
                    (None, Some(after)) => after.stamp,
                    (None, None) => continue,
                };
                out.push(Change::Stamp {
                    object,
                    field,
                    key: key.clone(),
                    stamped: Stamped { stamp, value },
                });
            }
        }
        (Value::Grid(held), Value::Grid(wanted)) if held != wanted => {
            out.push(grid_change(object, field, held, wanted));
        }
        (Value::Text(held), Value::Text(wanted)) => {
            for op in splices(held, &wanted.visible(), text_regions, char_boundary) {
                out.push(Change::Text { object, field, op });
            }
        }
        (Value::Series(held), Value::Series(wanted)) => {
            for op in splices(held, &wanted.visible(), changed_regions, |_, _| true) {
                out.push(Change::Series { object, field, op });
            }
        }
        // Its marks follow once its text is spliced (`mark_changes`).
        (Value::Rich(held), Value::Rich(wanted)) => {
            for op in splices(
                &held.text,
                &wanted.text.visible(),
                text_regions,
                char_boundary,
            ) {
                out.push(Change::Text { object, field, op });
            }
        }
        _ => {}
    }
}

/// Regions that differ with fewer than this many items alike between them are spliced as one:
/// a word changed in a few places is one replacement, not one per letter.
const NEAR: usize = 8;

/// The most bytes in each of two texts to be compared a character at a time (`text_regions`).
const COMPARED_BY_CHARACTER: usize = 256;

/// Where two texts differ: whole lines that one of them lacks, within those both have others of
/// whole words, and so character by character, so that no line's end is taken for that of another.
/// Longer runs of other words are other text between how they start and end alike.
fn text_regions(old: &[u8], new: &[u8]) -> Vec<Region> {
    let ends_line = |a: &u8, _: &u8| *a != b'\n';
    pieces_changed(old, new, ends_line, |held, wanted| {
        let within = pieces_changed(held, wanted, in_one_word, |held, wanted| {
            match held.len().max(wanted.len()) <= COMPARED_BY_CHARACTER {
                true => changed_regions(held, wanted),
                false => vec![between_ends(held, wanted)],
            }
        });
        // Lines alike in no more than how the last ends are other lines.
        match within.as_slice() {
            [(a, b)] if (a.start, b.start) == (0, 0) && held[a.end..] == *b"\n" => {
                vec![(0..held.len(), 0..wanted.len())]
            }
            _ => within,
        }
    })
}

/// Whether `b` goes on the word `a`, before it, is in: up to and with the space after it, and each
/// character that is not ASCII, some of which are in no spaced words, a word of its own.
fn in_one_word(a: &u8, b: &u8) -> bool {
    let starts_character = b & 0xC0 != 0x80;
    !(a.is_ascii_whitespace() || starts_character && !(a.is_ascii() && b.is_ascii()))
}

/// Where two texts differ, taken in pieces of the bytes `together` says go together: whole pieces
/// that one of them lacks, and what `within` finds in those both have others of.
fn pieces_changed(
    old: &[u8],
    new: &[u8],
    together: fn(&u8, &u8) -> bool,
    within: impl Fn(&[u8], &[u8]) -> Vec<Region>,
) -> Vec<Region> {
    let pieces = |text| <[u8]>::chunk_by(text, together).collect::<Vec<&[u8]>>();
    let (old_pieces, new_pieces) = (pieces(old), pieces(new));
    let (old_starts, new_starts) = (starts(&old_pieces), starts(&new_pieces));
    let mut regions = Vec::new();
    for (held, wanted) in changed_regions(&old_pieces, &new_pieces) {
        let held = old_starts[held.start]..old_starts[held.end];
        let wanted = new_starts[wanted.start]..new_starts[wanted.end];
        if held.is_empty() || wanted.is_empty() {
            regions.push((held, wanted));
            continue;
        }
        let from = (held.start, wanted.start);
        let within = within(&old[held], &new[wanted]).into_iter();
        regions.extend(within.map(|region| moved(region, from)));
    }
    regions
}

/// Where each piece starts, and the last ends.
fn starts(pieces: &[&[u8]]) -> Vec<usize> {
    let mut at = 0;
    let ends = pieces.iter().map(|piece| {
        at += piece.len();
        at
    });
    std::iter::once(0).chain(ends).collect()
}

/// The splices that make `held` show `wanted`, one for each region where the two differ (those
/// `regions` gives, the ones `NEAR` each other joined), each region's ends where
/// `boundary` says both may be cut (a text's, between characters). Made from the last region
/// to the first, each against `held` as the splices before it left it, so applied in order
/// they leave what lies between the regions untouched.
fn splices<T: Clone + Eq + std::hash::Hash>(
    held: &Sequence<T>,
    wanted: &[T],
    regions: fn(&[T], &[T]) -> Vec<Region>,
    boundary: fn(&[T], usize) -> bool,
) -> Vec<be_lib_sequence::SeqOp<T>> {
    let shown = held.visible();
    let changed = regions(&shown, wanted);
    let mut regions: Vec<Region> = Vec::new();
    for (mut old, mut new) in changed {
        // What lies before a region is alike in both, so both its starts move back together.
        while old.start > 0
            && new.start > 0
            && !(boundary(&shown, old.start) && boundary(wanted, new.start))
        {
            old.start -= 1;
            new.start -= 1;
        }
        match regions.last_mut() {
            Some(last) if old.start < last.0.end + NEAR => {
                last.0.end = last.0.end.max(old.end);
                last.1.end = last.1.end.max(new.end);
            }
            _ => regions.push((old, new)),
        }
        let Some((old, new)) = regions.last_mut() else {
            continue;
        };
        while old.end < shown.len()
            && new.end < wanted.len()
            && !(boundary(&shown, old.end) && boundary(wanted, new.end))
        {
            old.end += 1;
            new.end += 1;
        }
    }
    let mut work: Option<Sequence<T>> = None;
    let mut ops = Vec::new();
    let count = regions.len();
    for (at, (old, new)) in regions.into_iter().rev().enumerate() {
        let sequence = work.as_ref().unwrap_or(held);
        let Some(op) = sequence.replace(local_client(), old, wanted[new].to_vec()) else {
            continue;
        };
        // The next splice is made against this one applied, its ids after this one's.
        if at + 1 < count {
            work.get_or_insert_with(|| held.clone()).apply(&op);
        }
        ops.push(op);
    }
    ops
}

/// Whether `at` falls between two characters of the UTF-8 `bytes` (or at either end).
fn char_boundary(bytes: &[u8], at: usize) -> bool {
    bytes.get(at).is_none_or(|byte| byte & 0xC0 != 0x80)
}

/// What a mark formats: its visible range in its text, its scope, how it grows, its key and
/// value.
type Formatted = (
    std::ops::Range<usize>,
    Scope,
    Expand,
    Name,
    Option<MarkValue>,
);

fn formatted(rich: &Rich, mark: &be_lib_sequence::marks::Mark) -> Option<Formatted> {
    let op = &mark.op;
    let range = Marks::span(&rich.text, op)?;
    Some((range, op.scope, op.expand, op.key.clone(), op.value.clone()))
}

/// The marks that make the rich text in `work`'s field `field` of `object` (its text spliced
/// to `wanted`'s already) format what `wanted`'s do: each of its own that formats what none of
/// `wanted`'s does unmarked, and each of `wanted`'s it lacks marked anew over its text. Marks
/// are matched as a multiset of what they format, so it is linear in the marks of both.
fn mark_changes(
    work: &mut crate::Tree,
    object: ObjectId,
    field: u16,
    wanted: &Rich,
    apply: &mut impl FnMut(&mut crate::Tree, Change),
) {
    let Some(Value::Rich(held)) = work.value(object, field) else {
        return;
    };
    let wanted_formats: Vec<Formatted> = wanted
        .marks
        .marks()
        .iter()
        .filter_map(|mark| formatted(wanted, mark))
        .collect();
    // How many of each `wanted` holds that no mark held here matches yet.
    let mut unmatched: HashMap<&Formatted, usize> = HashMap::new();
    for formats in &wanted_formats {
        *unmatched.entry(formats).or_default() += 1;
    }
    let mut unmarked = Vec::new();
    for mark in held.marks.marks() {
        let Some(formats) = formatted(held, mark) else {
            continue;
        };
        match unmatched.get_mut(&formats) {
            Some(left) if *left > 0 => *left -= 1,
            _ => unmarked.push(mark.id),
        }
    }
    let mut lacking = Vec::new();
    for formats in &wanted_formats {
        if let Some(left) = unmatched.get_mut(formats)
            && *left > 0
        {
            *left -= 1;
            lacking.push(formats.clone());
        }
    }
    // The text is not changed by marks: its bytes are read once for all the marks made.
    let bytes = held.text.items();
    for id in unmarked {
        apply(work, Change::Unmark { object, field, id });
    }
    for (range, scope, expand, key, value) in lacking {
        let Some(Value::Rich(held)) = work.value(object, field) else {
            return;
        };
        let Some(op) = Marks::op(&held.text, &bytes, range, scope, expand, &key, value) else {
            continue;
        };
        let mark = be_lib_sequence::marks::Mark {
            id: held.marks.next_id(local_client()),
            op,
        };
        apply(
            work,
            Change::Mark {
                object,
                field,
                mark,
            },
        );
    }
}

/// The paint, or reshape and paint, that makes a grid holding `held` hold `wanted`.
fn grid_change(object: ObjectId, field: u16, held: &Cells, wanted: &Cells) -> Change {
    let bounds = wanted.bounds();
    let size = match bounds.area() {
        0 => 0,
        area => wanted.bytes().len() / area,
    };
    let blank = vec![0; size];
    let cells: Vec<Paint> = bounds
        .points()
        .filter_map(|(x, y)| {
            let value = wanted.get(x, y)?;
            let kept = held.get(x, y).unwrap_or(&blank);
            (kept != value).then(|| Paint {
                x,
                y,
                expected: None,
                value: value.to_vec(),
            })
        })
        .collect();
    match held.bounds() == bounds {
        true => Change::Paint {
            object,
            field,
            cells,
        },
        false => Change::Reshape {
            object,
            field,
            expected: Some(held.bounds()),
            bounds,
            cells,
        },
    }
}
