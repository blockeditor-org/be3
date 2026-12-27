use be_block_commit::MergeResult;
use be_block_model::{Change, Document, Edit, Model, ObjectId, Step, Touched};
use uuid::Uuid;

use crate::{BlockContent, BlockMove, ChildChange, ContentError, LiveEdit, Merge, Undo};

pub trait Root: Model + Send + Sync + 'static {
    const CONTENT_TYPE: Uuid;

    fn undoable(change: &Change) -> bool {
        let _ = change;
        true
    }

    fn name(&self) -> Option<String> {
        None
    }

    fn references(&self) -> Vec<Uuid> {
        Vec::new()
    }

    fn references_in(&self, organization: Uuid) -> Vec<Uuid> {
        let _ = organization;
        self.references()
    }

    fn child_edit(&self, change: ChildChange) -> Option<Edit> {
        let _ = change;
        None
    }

    /// `child_edit` for a document, made as `client`: what a type overrides when following a
    /// child needs more than the root's values, such as editing a sequence (a block URL inside
    /// text). A type whose references live in its content takes `Replace` here or in
    /// `child_edit`, so unlinking a reference works whether an editor has the block open or not.
    fn child_edit_in(document: &Document<Self>, change: ChildChange, client: u64) -> Option<Edit>
    where
        Self: Sized,
    {
        let _ = client;
        document.root().child_edit(change)
    }

    fn describe(&self, metadata: &mut crate::BlockMetadata) {
        let _ = metadata;
    }

    /// Merges two documents from their common base: the model's merge, and the number of
    /// conflicts it left (`Document::merge`), unless the type knows better.
    fn merge_in(
        base: &Document<Self>,
        ours: &Document<Self>,
        theirs: &Document<Self>,
    ) -> (Document<Self>, usize)
    where
        Self: Sized,
    {
        Document::merge(base, ours, theirs)
    }

    fn name_in(document: &Document<Self>) -> Option<String>
    where
        Self: Sized,
    {
        document.root().name()
    }

    fn references_of(document: &Document<Self>, organization: Uuid) -> Vec<Uuid>
    where
        Self: Sized,
    {
        document.root().references_in(organization)
    }

    fn describe_in(document: &Document<Self>, metadata: &mut crate::BlockMetadata)
    where
        Self: Sized,
    {
        document.root().describe(metadata);
    }

    /// `BlockContent::search_text` for a document, which is loaded whole: every document,
    /// which the host narrows to the keys it asked for. A document whose `source` is in
    /// `indexed` may leave out its body, which the index holds.
    fn search_text_in(
        document: &Document<Self>,
        indexed: &std::collections::HashSet<crate::PartRef>,
    ) -> Vec<crate::SearchDocument>
    where
        Self: Sized,
    {
        let _ = (document, indexed);
        Vec::new()
    }
}

impl<R: Root> BlockContent for Document<R> {
    const CONTENT_TYPE: Uuid = R::CONTENT_TYPE;

    const FROZEN: bool = <R as be_wasm_schema::Encode>::FROZEN;

    fn schema() -> String {
        be_wasm_schema::Descriptor::of::<R>().to_string()
    }

    fn encode(&self) -> Vec<u8> {
        self.to_bytes()
    }

    fn decode(bytes: &[u8]) -> Result<Self, ContentError> {
        Document::from_bytes(bytes).map_err(|_| ContentError::Malformed("model document"))
    }

    fn parts(&self) -> crate::Part<'_> {
        self.vault_parts()
    }

    fn saved(&mut self, saved: &[be_lib_parts::SavedPart]) {
        Document::saved(self, saved);
    }

    fn from_stored(stored: &crate::Stored) -> Result<Self, ContentError> {
        Document::from_stored(stored).map_err(|_| ContentError::Malformed("model document"))
    }

    fn reads_whole(&self) -> bool {
        Document::reads_whole(self)
    }

    /// Cut to what a block's name may be (`metadata::clip_name`), whatever the content holds.
    fn name(&self) -> Option<String> {
        R::name_in(self).map(|name| crate::metadata::clip_name(&name).to_owned())
    }

    fn references(&self) -> Vec<Uuid> {
        joined(self.root().references(), self.block_refs())
    }

    fn references_in(&self, organization: Uuid) -> Vec<Uuid> {
        joined(R::references_of(self, organization), self.block_refs())
    }

    fn describe(&self, metadata: &mut crate::BlockMetadata) {
        R::describe_in(self, metadata);
    }

    fn search_text(
        &self,
        _: Option<&std::collections::HashSet<String>>,
        indexed: &std::collections::HashSet<crate::PartRef>,
        _: crate::PartReader,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<Vec<crate::SearchDocument>, String>>>> {
        Box::pin(std::future::ready(Ok(R::search_text_in(self, indexed))))
    }
}

fn joined(mut references: Vec<Uuid>, more: Vec<Uuid>) -> Vec<Uuid> {
    let mut seen: std::collections::HashSet<Uuid> = references.iter().copied().collect();
    references.extend(more.into_iter().filter(|id| seen.insert(*id)));
    references
}

impl<R: Root> LiveEdit for Document<R> {
    type Op = Edit;

    fn apply(&mut self, operation: &Self::Op) {
        Document::apply(self, operation);
    }

    fn apply_touching(&mut self, operation: &Self::Op, touched: &mut Vec<Touched>) {
        Document::apply_touching(self, operation, touched);
    }

    fn apply_beneath(
        &mut self,
        confirmed: &mut Self,
        operation: &Self::Op,
        local: &[Self::Op],
        touched: &mut Vec<Touched>,
    ) {
        Document::rebase(self, confirmed, operation, local, touched);
    }

    fn child_operations(&self, change: ChildChange, client: u64) -> Option<Vec<Self::Op>> {
        R::child_edit_in(self, change, client).map(|edit| vec![edit])
    }

    fn absorb_operation(operation: &mut Self::Op, next: Self::Op) -> Option<Self::Op> {
        for change in next.0 {
            // Of two stamped puts to a key the higher stamp wins whatever else is merged, so the
            // other is dropped: a burst of writes to one view state is one put. A later put is
            // the higher unless an earlier was ranked above it (`Stamp::ranked`), when it is a
            // no-op.
            if let Change::Stamp {
                object,
                field,
                key,
                stamped,
            } = &change
            {
                let same = |held: &Change| match held {
                    Change::Stamp {
                        object: held_object,
                        field: held_field,
                        key: held_key,
                        stamped: held_stamped,
                    } if held_object == object && held_field == field && held_key == key => {
                        Some(held_stamped.stamp)
                    }
                    _ => None,
                };
                if operation
                    .0
                    .iter()
                    .any(|held| same(held).is_some_and(|held| held > stamped.stamp))
                {
                    continue;
                }
                operation.0.retain(|held| same(held).is_none());
            }
            // A later set of a field leaves an earlier one in the edit nothing to do when
            // nothing else in it reads or changes the field or its object as a whole (a
            // conditional set or put, an add, a reshape, text, a removal that compares every
            // field): a drag's frames are one write.
            if let Change::Set { object, field, .. } = &change {
                let alone = operation
                    .0
                    .iter()
                    .all(|held| !reads_field(held, *object, *field));
                if alone {
                    operation.0.retain(|held| {
                        !matches!(held, Change::Set { object: o, field: f, .. }
                            if o == object && f == field)
                    });
                }
            }
            let leftover = match (operation.0.last_mut(), change) {
                (
                    Some(Change::Text { object, field, op }),
                    Change::Text {
                        object: next_object,
                        field: next_field,
                        op: next_op,
                    },
                ) if *object == next_object && *field == next_field => {
                    op.absorb(next_op).map(|op| Change::Text {
                        object: next_object,
                        field: next_field,
                        op,
                    })
                }
                (_, change) => Some(change),
            };
            operation.0.extend(leftover);
        }
        None
    }

    fn follow(&mut self, other: &Self) {
        Document::follow(self, other);
    }

    fn carry_over(
        operation: &Self::Op,
        before: &Self,
        after: &Self,
        client: u64,
    ) -> Option<Self::Op> {
        Document::carry_over(operation, before, after, client)
    }

    fn lands(&self, operation: &Self::Op) -> bool {
        Document::lands(self, operation)
    }

    fn holds(&self, operation: &Self::Op) -> bool {
        Document::holds(self, operation)
    }

    fn names_positions() -> bool {
        Document::<R>::names_positions()
    }

    fn session_state(&self) -> Vec<u8> {
        Document::session_state(self)
    }

    fn session_schema() -> String {
        Document::<R>::session_schema()
    }

    fn adopt_session_state(&mut self, state: &[u8]) -> Result<(), ContentError> {
        Document::adopt_session_state(self, state)
            .map_err(|_| ContentError::Malformed("session state"))
    }
}

impl<R: Root> Merge for Document<R> {
    fn merge3(base: &Self, ours: &Self, theirs: &Self) -> MergeResult<Self> {
        match R::merge_in(base, ours, theirs) {
            (value, 0) => MergeResult::Clean(value),
            (value, conflicts) => MergeResult::Conflicted { value, conflicts },
        }
    }
}

impl<R: Root> Undo for Document<R> {
    type Step = Step;

    fn step(&self, operation: &Self::Op) -> Option<Self::Step> {
        if operation.0.iter().all(R::undoable) {
            return Document::step(self, operation);
        }
        let kept = Edit(
            operation
                .0
                .iter()
                .filter(|change| R::undoable(change))
                .cloned()
                .collect(),
        );
        match kept.0.is_empty() {
            true => None,
            false => Document::step(self, &kept),
        }
    }

    fn absorb(previous: &mut Self::Step, next: Self::Step) -> Result<(), Self::Step> {
        previous.absorb(next)
    }

    fn then(previous: &mut Self::Step, next: Self::Step) {
        previous.then(next);
    }

    fn revert(&self, step: &Self::Step) -> Vec<Self::Op> {
        vec![step.undo()]
    }

    fn reapply(&self, step: &Self::Step) -> Vec<Self::Op> {
        vec![step.redo()]
    }

    fn step_move(&self, step: &Step, of: &BlockMove, undone: bool) -> Vec<Edit> {
        let standing: Vec<_> = of
            .changes(false)
            .filter_map(|change| R::child_edit_in(self, change, 0))
            .flat_map(|edit| edit.0)
            .filter_map(|change| match change {
                Change::Remove { object } => Some(object),
                _ => None,
            })
            .collect();
        vec![step.of_a_move(self, undone, &standing, BlockContent::references)]
    }
}

/// Whether `change` reads or changes `field` of `object` other than by a plain set, or acts on
/// `object` whole, so that an earlier set of the field still matters to it.
fn reads_field(change: &Change, object: ObjectId, field: u16) -> bool {
    match change {
        Change::Set { .. } => false,
        Change::Remove { object: o } | Change::RemoveIf { object: o, .. } => *o == object,
        Change::SetIf {
            object: o,
            field: f,
            ..
        }
        | Change::Add {
            object: o,
            field: f,
            ..
        }
        | Change::Put {
            object: o,
            field: f,
            ..
        }
        | Change::PutIf {
            object: o,
            field: f,
            ..
        }
        | Change::Paint {
            object: o,
            field: f,
            ..
        }
        | Change::Reshape {
            object: o,
            field: f,
            ..
        }
        | Change::Stamp {
            object: o,
            field: f,
            ..
        }
        | Change::Text {
            object: o,
            field: f,
            ..
        }
        | Change::Mark {
            object: o,
            field: f,
            ..
        }
        | Change::Unmark {
            object: o,
            field: f,
            ..
        }
        | Change::Series {
            object: o,
            field: f,
            ..
        } => *o == object && *f == field,
        Change::Insert { place, .. }
        | Change::Move { place, .. }
        | Change::MoveRange { place, .. } => place.object == object && place.field == field,
    }
}
