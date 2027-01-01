//! Moving a pending edit across a session restart
//! (projects/be3/decisions/sessions_restart_when_their_state_outgrows_the_content.md): the same visible
//! content loaded afresh has new positions, so whatever names positions travels as what it
//! visibly did.

use std::ops::Range;

use be_lib_sequence::marks::{Mark, Marks, Rich, Seed};
use be_lib_sequence::{SeqOp, Sequence, Splice};

use crate::{Change, Edit, Model, ObjectId, Value};

impl<R: Model> crate::Document<R> {
    /// `edit`, made on `before`, as `client` applies it to `after`: the same visible content
    /// loaded afresh. A text or series operation is rebuilt from the visible splices it makes on
    /// `before` (what it shows inserted by `client`), a mark from the formats it leaves, and
    /// every other change names objects, which keep their ids, and travels unchanged unless the
    /// object it changes is gone from `after`. None when nothing of it is left. Such a change
    /// is lost even if the object comes back after (a peer's undo of its removal): carried, it
    /// would have landed then.
    pub fn carry_over(edit: &Edit, before: &Self, after: &Self, client: u64) -> Option<Edit> {
        let mut before = before.clone();
        let mut after = after.clone();
        let mut carried = Vec::new();
        for (index, change) in edit.0.iter().enumerate() {
            let moved = match change {
                Change::Text { object, field, op } => {
                    let (Some(old), Some(new)) = (
                        text_of(before.tree.value(*object, *field)),
                        text_of(after.tree.value(*object, *field)),
                    ) else {
                        continue;
                    };
                    rebuilt(old, new, op, client)
                        .into_iter()
                        .map(|op| Change::Text {
                            object: *object,
                            field: *field,
                            op,
                        })
                        .collect()
                }
                Change::Series { object, field, op } => {
                    let (Some(Value::Series(old)), Some(Value::Series(new))) = (
                        before.tree.value(*object, *field),
                        after.tree.value(*object, *field),
                    ) else {
                        continue;
                    };
                    rebuilt(old, new, op, client)
                        .into_iter()
                        .map(|op| Change::Series {
                            object: *object,
                            field: *field,
                            op,
                        })
                        .collect()
                }
                Change::Mark { object, field, .. } | Change::Unmark { object, field, .. } => {
                    let (Some(Value::Rich(old)), Some(Value::Rich(new))) = (
                        before.tree.value(*object, *field),
                        after.tree.value(*object, *field),
                    ) else {
                        continue;
                    };
                    let mut changed = old.clone();
                    let key = match change {
                        Change::Mark { mark, .. } => {
                            changed.mark(mark.clone());
                            mark.op.key.clone()
                        }
                        Change::Unmark { id, .. } => {
                            let Some(key) = old.marks.get(*id).map(|mark| mark.op.key.clone())
                            else {
                                continue;
                            };
                            changed.unmark(*id);
                            key
                        }
                        _ => continue,
                    };
                    repainted(old, &changed, new, key.as_str(), client)
                        .into_iter()
                        .map(|mark| Change::Mark {
                            object: *object,
                            field: *field,
                            mark,
                        })
                        .collect()
                }
                // One that names an object the content loaded afresh lacks has nothing left
                // to change.
                change => match target(change) {
                    Some(object) if object != ObjectId::ROOT && !after.tree.contains(object) => {
                        Vec::new()
                    }
                    _ => vec![change.clone()],
                },
            };
            // The last has none after it to be made on it, and a large text is not copied for it.
            if index + 1 < edit.0.len() {
                before.change(change);
                for change in &moved {
                    after.change(change);
                }
            }
            carried.extend(moved);
        }
        (!carried.is_empty()).then_some(Edit(carried))
    }

    /// Whether `edit` as it is does something here, as far as what it names goes: whether each
    /// text and series it edits has something of what it names, each object it changes is there,
    /// and each mark formats something.
    pub fn lands(&self, edit: &Edit) -> bool {
        self.each_change(edit, |on, change| match change {
            Change::Text { object, field, op } => {
                text_of(on.tree.value(*object, *field)).is_some_and(|text| text.applies(op))
            }
            Change::Series { object, field, op } => {
                matches!(on.tree.value(*object, *field), Some(Value::Series(held)) if held.applies(op))
            }
            Change::Mark { object, field, .. } | Change::Unmark { object, field, .. } => {
                let seeds = |on: &Self| match on.tree.value(*object, *field) {
                    Some(Value::Rich(rich)) => rich.seeds(),
                    _ => Vec::new(),
                };
                let mut marked = on.clone();
                marked.change(change);
                seeds(on) != seeds(&marked)
            }
            change => target(change).is_none_or(|object| on.tree.contains(object)),
        })
    }

    /// Whether this document holds the text and the objects `edit` names: each change of it finds
    /// what it was made on, though it may change nothing there.
    pub fn holds(&self, edit: &Edit) -> bool {
        self.each_change(edit, |on, change| match change {
            Change::Text { object, field, op } => {
                text_of(on.tree.value(*object, *field)).is_some_and(|text| text.knows(op))
            }
            Change::Series { object, field, op } => {
                matches!(on.tree.value(*object, *field), Some(Value::Series(held)) if held.knows(op))
            }
            Change::Mark {
                object,
                field,
                mark,
            } => {
                matches!(on.tree.value(*object, *field), Some(Value::Rich(rich)) if Marks::span(&rich.text, &mark.op).is_some())
            }
            change => target(change).is_none_or(|object| on.tree.contains(object)),
        })
    }

    /// Whether `finds` says so of each change of `edit`, of this document with those before it
    /// made.
    fn each_change(&self, edit: &Edit, finds: impl Fn(&Self, &Change) -> bool) -> bool {
        let mut on = self.clone();
        edit.0.iter().enumerate().all(|(index, change)| {
            let found = finds(&on, change);
            if index + 1 < edit.0.len() {
                on.change(change);
            }
            found
        })
    }
}

/// The existing object `change` changes, removes or moves, if it names one.
fn target(change: &Change) -> Option<ObjectId> {
    match change {
        Change::Set { object, .. }
        | Change::SetIf { object, .. }
        | Change::Add { object, .. }
        | Change::Put { object, .. }
        | Change::PutIf { object, .. }
        | Change::Paint { object, .. }
        | Change::Reshape { object, .. }
        | Change::Remove { object, .. }
        | Change::RemoveIf { object, .. }
        | Change::Move { object, .. }
        | Change::Stamp { object, .. } => Some(*object),
        Change::Insert { .. }
        | Change::MoveRange { .. }
        | Change::Text { .. }
        | Change::Mark { .. }
        | Change::Unmark { .. }
        | Change::Series { .. } => None,
    }
}

fn text_of(value: Option<&Value>) -> Option<&Sequence<u8>> {
    match value? {
        Value::Text(sequence) => Some(sequence),
        Value::Rich(rich) => Some(&rich.text),
        _ => None,
    }
}

/// What a splice showed that the splices after it left, in order.
struct Shown {
    splice: usize,
    range: Range<usize>,
}

/// Moves `shown` as `splice` moves what is after it, and cuts out what it removes.
fn spliced(shown: Vec<Shown>, splice: &Splice) -> Vec<Shown> {
    let cut = splice.at..splice.at + splice.removed;
    let mut left = Vec::new();
    for Shown {
        splice: from,
        range,
    } in shown
    {
        let before = range.start..range.end.min(cut.start);
        let after = range.start.max(cut.end)..range.end;
        let moved = |at: usize| at - splice.removed + splice.inserted;
        if !before.is_empty() {
            left.push(Shown {
                splice: from,
                range: before,
            });
        }
        if !after.is_empty() {
            left.push(Shown {
                splice: from,
                range: moved(after.start)..moved(after.end),
            });
        }
    }
    left
}

/// `op` on `old` as operations on `new`, which shows the same items: each visible splice it
/// made, replayed as a delete and an insert by `client` of what it showed.
fn rebuilt<T: Clone>(
    old: &Sequence<T>,
    new: &Sequence<T>,
    op: &SeqOp<T>,
    client: u64,
) -> Vec<SeqOp<T>> {
    let mut old = old.clone();
    let mut new = new.clone();
    let Some(splices) = old.apply(op) else {
        return Vec::new();
    };
    let mut shown = Vec::new();
    for (index, splice) in splices.iter().enumerate() {
        shown = spliced(shown, splice);
        shown.push(Shown {
            splice: index,
            range: splice.at..splice.at + splice.inserted,
        });
    }
    shown.sort_by_key(|shown| shown.range.start);
    let visible = old.visible();
    let mut ops = Vec::new();
    for (index, Splice { at, removed, .. }) in splices.into_iter().enumerate() {
        if removed > 0
            && let Some(delete) = new.delete(at..at + removed)
        {
            new.apply(&delete);
            ops.push(delete);
        }
        let items: Vec<T> = shown
            .iter()
            .filter(|shown| shown.splice == index)
            .flat_map(|shown| visible[shown.range.clone()].iter().cloned())
            .collect();
        if let Some(insert) = new.insert(client, at, items) {
            new.apply(&insert);
            ops.push(insert);
        }
    }
    ops
}

/// Marks that give `new` the formats of `key` that `changed` has and `old` lacked: each run the
/// change painted, and each it cleared.
fn repainted(old: &Rich, changed: &Rich, new: &Rich, key: &str, client: u64) -> Vec<Mark> {
    let of_key = |rich: &Rich| -> Vec<Seed> {
        rich.seeds()
            .into_iter()
            .filter(|seed| seed.key.as_str() == key)
            .collect()
    };
    let before = of_key(old);
    let after = of_key(changed);
    let mut new = new.clone();
    let bytes = new.text.items();
    let cleared = before
        .iter()
        .filter(|seed| !after.contains(seed))
        .map(|seed| (seed, None));
    let painted = after
        .iter()
        .filter(|seed| !before.contains(seed))
        .map(|seed| (seed, Some(seed.value.clone())));
    let mut marks = Vec::new();
    for (seed, value) in cleared.chain(painted) {
        let Some(op) = Marks::op(
            &new.text,
            &bytes,
            seed.range.clone(),
            seed.scope,
            seed.expand,
            &seed.key,
            value,
        ) else {
            continue;
        };
        marks.push(new.marks.mint(&new.text, client, op));
    }
    marks
}
