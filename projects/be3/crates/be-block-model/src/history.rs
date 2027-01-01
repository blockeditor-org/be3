use uuid::Uuid;

use crate::{Change, Document, Edit, Kind, Model, ObjectId, SeqOp, Tree};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Step {
    undo: Vec<Change>,
    redo: Vec<Change>,
}

impl Step {
    pub fn undo(&self) -> Edit {
        self.undo.iter().rev().cloned().collect()
    }

    pub fn redo(&self) -> Edit {
        Edit(self.redo.clone())
    }

    /// `undo`, or `redo` unless `undone`, of a step that is a container's part of a move, whose
    /// objects the other container has: what it takes out goes only while it is as the step left
    /// it, or is one of `whole` and holds none of the document's `references` the step did not
    /// bring, which nothing else would hold. One edited since stays as it is.
    pub fn of_a_move<R: Model>(
        &self,
        document: &Document<R>,
        undone: bool,
        whole: &[ObjectId],
        references: impl Fn(&Document<R>) -> Vec<Uuid>,
    ) -> Edit {
        let (edit, made) = match undone {
            true => (self.undo(), self.redo()),
            false => (self.redo(), self.undo()),
        };
        let taken = |change: &Change| match change {
            Change::Remove { object, .. } | Change::RemoveIf { object, .. } => Some(*object),
            _ => None,
        };
        let tops: Vec<ObjectId> = edit.0.iter().filter_map(taken).collect();
        if tops.is_empty() {
            return edit;
        }
        let tree = &document.tree;
        let mut left = tree.clone();
        for top in &tops {
            left.remove(*top);
        }
        for change in &made.0 {
            left.apply(R::kind, change);
        }
        let referred = |tree: Tree| references(&Document::from_tree(tree));
        let brought = referred(left.clone());
        let mut added = references(document);
        added.retain(|block| !brought.contains(block));
        let holds_added = |object: ObjectId| {
            if added.is_empty() {
                return false;
            }
            let mut alone = tree.clone();
            for top in tops.iter().filter(|top| **top != object) {
                alone.remove(*top);
            }
            referred(alone).iter().any(|block| added.contains(block))
        };
        let inside: std::collections::HashSet<ObjectId> =
            tops.iter().flat_map(|top| tree.subtree_ids(*top)).collect();
        edit.0
            .into_iter()
            .filter_map(|change| match taken(&change) {
                Some(object) if whole.contains(&object) => {
                    (!holds_added(object)).then(|| document.removal(object, &[]))
                }
                // Someone else's edit may come before it in the order yet.
                Some(object) if tree.same_subtree(&left, object) => Some(Change::RemoveIf {
                    object,
                    expected: tree.fields_of(object)?.clone(),
                    held: tree.nested(R::kind, object),
                }),
                Some(_) => None,
                None => (!inside.contains(&within(&change))).then_some(change),
            })
            .collect()
    }

    pub fn absorb(&mut self, next: Self) -> Result<(), Self> {
        if strokes(&self.redo, &next.redo) || typing(&self.redo, &next.redo) {
            self.undo.extend(next.undo);
            self.redo.extend(next.redo);
            return Ok(());
        }
        let chained = self.redo.len() == next.redo.len()
            && self
                .redo
                .iter()
                .zip(&next.redo)
                .all(|(done, following)| follows(done, following));
        if !chained {
            return Err(next);
        }
        for (undo, latest) in self.undo.iter_mut().zip(next.undo) {
            match (undo, latest) {
                (
                    Change::SetIf { expected, .. },
                    Change::SetIf {
                        expected: after, ..
                    },
                ) => {
                    *expected = after;
                }
                (
                    Change::PutIf { expected, .. },
                    Change::PutIf {
                        expected: after, ..
                    },
                ) => {
                    *expected = after;
                }
                _ => {}
            }
        }
        for (redo, latest) in self.redo.iter_mut().zip(next.redo) {
            match (redo, latest) {
                (Change::SetIf { value, .. }, Change::SetIf { value: after, .. }) => {
                    *value = after;
                }
                (Change::PutIf { value, .. }, Change::PutIf { value: after, .. }) => {
                    *value = after;
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn then(&mut self, next: Self) {
        let Err(next) = self.absorb(next) else {
            return;
        };
        for (undo, redo) in next.undo.into_iter().zip(next.redo) {
            match self.overwritten_by(&redo) {
                Some(index) => {
                    replace_value(&mut self.redo[index], redo);
                    replace_expected(&mut self.undo[index], undo);
                }
                None => {
                    self.undo.push(undo);
                    self.redo.push(redo);
                }
            }
        }
    }

    fn overwritten_by(&self, next: &Change) -> Option<usize> {
        let written = register(next)?;
        for (index, done) in self.redo.iter().enumerate().rev() {
            if register(done)? == written {
                return follows(done, next).then_some(index);
            }
        }
        None
    }
}

/// The object `change` changes, or changes a list of.
fn within(change: &Change) -> ObjectId {
    match change {
        Change::Insert { place, .. } | Change::MoveRange { place, .. } => place.object,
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
        | Change::Stamp { object, .. }
        | Change::Text { object, .. }
        | Change::Mark { object, .. }
        | Change::Unmark { object, .. }
        | Change::Series { object, .. } => *object,
    }
}

fn register(change: &Change) -> Option<(ObjectId, u16, Option<&[u8]>)> {
    match change {
        Change::Set { object, field, .. } | Change::SetIf { object, field, .. } => {
            Some((*object, *field, None))
        }
        Change::Put {
            object, field, key, ..
        }
        | Change::PutIf {
            object, field, key, ..
        } => Some((*object, *field, Some(key))),
        _ => None,
    }
}

fn replace_value(done: &mut Change, latest: Change) {
    match (done, latest) {
        (Change::SetIf { value, .. }, Change::SetIf { value: after, .. }) => *value = after,
        (Change::PutIf { value, .. }, Change::PutIf { value: after, .. }) => *value = after,
        _ => {}
    }
}

fn replace_expected(undo: &mut Change, latest: Change) {
    match (undo, latest) {
        (
            Change::SetIf { expected, .. },
            Change::SetIf {
                expected: after, ..
            },
        ) => *expected = after,
        (
            Change::PutIf { expected, .. },
            Change::PutIf {
                expected: after, ..
            },
        ) => *expected = after,
        _ => {}
    }
}

fn strokes(done: &[Change], following: &[Change]) -> bool {
    let Some(Change::Paint { object, field, .. }) = done.first() else {
        return false;
    };
    done.iter().chain(following).all(|change| {
        matches!(
            change,
            Change::Paint {
                object: painted,
                field: into,
                ..
            } if painted == object && into == field
        )
    })
}

fn typing(done: &[Change], following: &[Change]) -> bool {
    let Some(Change::Text { object, field, op }) = done.first() else {
        return false;
    };
    let deleting = matches!(op, SeqOp::Delete { .. });
    let burst = |op: &SeqOp<u8>| match deleting {
        true => matches!(op, SeqOp::Delete { .. }),
        false => matches!(op, SeqOp::Undelete { .. }),
    };
    done.iter().chain(following).all(|change| {
        matches!(
            change,
            Change::Text {
                object: edited,
                field: into,
                op,
            } if edited == object && into == field && burst(op)
        )
    })
}

fn follows(done: &Change, following: &Change) -> bool {
    match (done, following) {
        (
            Change::SetIf {
                object,
                field,
                list,
                value,
                ..
            },
            Change::SetIf {
                object: next_object,
                field: next_field,
                list: next_list,
                expected,
                ..
            },
        ) => object == next_object && field == next_field && list == next_list && value == expected,
        (
            Change::PutIf {
                object,
                field,
                key,
                value,
                ..
            },
            Change::PutIf {
                object: next_object,
                field: next_field,
                key: next_key,
                expected,
                ..
            },
        ) => object == next_object && field == next_field && key == next_key && value == expected,
        _ => false,
    }
}

fn independent(changes: &[Change]) -> bool {
    let mut slots = std::collections::HashSet::new();
    changes
        .iter()
        .all(|change| slot(change).is_some_and(|slot| slots.insert(slot)))
}

fn slot(change: &Change) -> Option<(ObjectId, u16, Option<&[u8]>)> {
    match change {
        Change::Add { object, field, .. }
        | Change::Paint { object, field, .. }
        | Change::Reshape { object, field, .. }
        | Change::Text { object, field, .. }
        | Change::Mark { object, field, .. }
        | Change::Unmark { object, field, .. }
        | Change::Series { object, field, .. } => Some((*object, *field, None)),
        Change::Stamp {
            object, field, key, ..
        } => Some((*object, *field, Some(key))),
        _ => register(change),
    }
}

pub(crate) fn step(tree: &Tree, root: fn() -> Kind, edit: &Edit) -> Option<Step> {
    let mut undo = Vec::new();
    let mut redo = Vec::new();
    match edit.0.as_slice() {
        [] => return None,
        [change] => {
            let (back, forward) = tree.inverse(root, change)?;
            undo.push(back);
            redo.push(forward);
        }
        changes if independent(changes) => {
            for change in changes {
                if let Some((back, forward)) = tree.inverse(root, change) {
                    undo.push(back);
                    redo.push(forward);
                }
            }
        }
        changes => {
            let mut scratch = tree.clone();
            for change in changes {
                if let Some((back, forward)) = scratch.inverse(root, change) {
                    undo.push(back);
                    redo.push(forward);
                }
                scratch.apply(root, change);
            }
        }
    }
    (!redo.is_empty()).then_some(Step { undo, redo })
}
