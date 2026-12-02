//! The changes that make one document into another (`Document::changes_to`), so an edit made
//! to a whole state (a document edited as data) travels as ordinary changes: merged, rebased
//! and undone like any other.

use std::collections::{BTreeSet, VecDeque};

use crate::grid::{Cells, Paint};
use crate::latest::Stamped;
use crate::marks::Rich;
use crate::{
    Anchor, Change, Document, Items, Model, Object, ObjectId, Place, Sequence, Value, local_client,
};

impl<R: Model> Document<R> {
    /// The changes that make this document into `new`: objects matched by id, each object `new`
    /// holds that this one lacks inserted, each one it lacks removed, list items moved into
    /// `new`'s order, and every other field set, added to, put, stamped, painted or spliced to
    /// what `new` holds. Applied to this document they give `new`; applied to one edited since
    /// (another device's edits rebased under them), they carry over only what differs between
    /// the two, as the edit a person would have made by hand. A rich text's marks are matched by
    /// id, so a mark of `new` over text that changed too lands where its positions still are.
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
                let mut previous: Option<ObjectId> = None;
                for item in wanted.ids() {
                    let anchor = previous.map_or(Anchor::Start, Anchor::After);
                    if work.contains(item) {
                        if !placed(&work, place, item, previous) {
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
            for (field, (held, wanted)) in held.fields.iter().zip(&wanted.fields).enumerate() {
                let field = u16::try_from(field).unwrap_or(u16::MAX);
                field_changes(id, field, held, wanted, &mut made);
            }
            for change in made {
                apply(&mut work, change);
            }
        }
        changes
    }
}

/// Whether `item` already stands in `place` right after `previous` (first, with none).
fn placed(work: &crate::Tree, place: Place, item: ObjectId, previous: Option<ObjectId>) -> bool {
    let Some(Value::List(items)) = work.value(place.object, place.field) else {
        return false;
    };
    let Some(at) = items.index_of(item) else {
        return false;
    };
    match previous {
        None => at == 0,
        Some(previous) => items.index_of(previous).is_some_and(|before| before + 1 == at),
    }
}

/// `object` as inserted alone into `place`: its lists empty, filled item by item after.
fn emptied(object: &Object, place: Place) -> Object {
    let fields = object
        .fields
        .iter()
        .map(|value| match value {
            Value::List(_) => Value::List(Items::from_ids(std::iter::empty())),
            other => other.clone(),
        })
        .collect();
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
        (Value::Count(held), Value::Count(wanted)) if held != wanted => out.push(Change::Add {
            object,
            field,
            by: wanted.saturating_sub(*held),
        }),
        (Value::Map(held), Value::Map(wanted)) => {
            let keys: BTreeSet<&Vec<u8>> = held.keys().chain(wanted.keys()).collect();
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
            let keys: BTreeSet<&Vec<u8>> = held.keys().chain(wanted.keys()).collect();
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
            if let Some(op) = splice(held, &wanted.visible()) {
                out.push(Change::Text { object, field, op });
            }
        }
        (Value::Series(held), Value::Series(wanted)) => {
            if let Some(op) = splice(held, &wanted.visible()) {
                out.push(Change::Series { object, field, op });
            }
        }
        (Value::Rich(held), Value::Rich(wanted)) => rich_changes(object, field, held, wanted, out),
        _ => {}
    }
}

/// The one splice that makes `held` show `wanted`: what lies between what both start and end
/// with, replaced.
fn splice<T: Clone + PartialEq>(
    held: &Sequence<T>,
    wanted: &[T],
) -> Option<be_lib_sequence::SeqOp<T>> {
    let shown = held.visible();
    if shown.as_ref() == wanted {
        return None;
    }
    let start = shown
        .iter()
        .zip(wanted)
        .take_while(|(held, wanted)| held == wanted)
        .count();
    let end = shown[start..]
        .iter()
        .rev()
        .zip(wanted[start..].iter().rev())
        .take_while(|(held, wanted)| held == wanted)
        .count();
    held.replace(
        local_client(),
        start..shown.len() - end,
        wanted[start..wanted.len() - end].to_vec(),
    )
}

/// A rich text's text spliced as a text is, then each mark `held` holds that `wanted` lacks
/// (or holds otherwise, under the same id) unmarked, and each of `wanted`'s it lacks marked.
fn rich_changes(object: ObjectId, field: u16, held: &Rich, wanted: &Rich, out: &mut Vec<Change>) {
    if let Some(op) = splice(&held.text, &wanted.text.visible()) {
        out.push(Change::Text { object, field, op });
    }
    for mark in held.marks.marks() {
        if wanted.marks.get(mark.id) != Some(mark) {
            out.push(Change::Unmark {
                object,
                field,
                id: mark.id,
            });
        }
    }
    for mark in wanted.marks.marks() {
        if held.marks.get(mark.id) != Some(mark) {
            out.push(Change::Mark {
                object,
                field,
                mark: mark.clone(),
            });
        }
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
