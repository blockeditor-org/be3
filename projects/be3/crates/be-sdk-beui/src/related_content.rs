use std::rc::Rc;

use beui::reactive::*;
use uuid::Uuid;

use be_block_content::Root;
use be_block_content::be_block_model::{Document, FieldRef, List, Model, ObjectId, ReadWhole};

use crate::{ContentProjection, Editor};

pub struct RelatedContent<C> {
    editor: Editor,
    id: Memo<Option<Uuid>>,
    marker: std::marker::PhantomData<fn() -> C>,
}

impl<C> Clone for RelatedContent<C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C> Copy for RelatedContent<C> {}

impl<C> RelatedContent<C>
where
    C: be_block_content::LiveEdit + Clone + Default,
{
    pub(crate) fn new(editor: Editor, id: Memo<Option<Uuid>>) -> Self {
        Self {
            editor,
            id,
            marker: std::marker::PhantomData,
        }
    }

    pub fn id(&self) -> Option<Uuid> {
        self.id.get_untracked()
    }

    pub fn projection(&self) -> Option<ContentProjection<C>> {
        self.id().map(|id| self.editor.content_of::<C>(id))
    }

    pub fn read<T>(&self, read: impl FnOnce(&C) -> T) -> Option<T> {
        self.projection()?.read(read).ok()
    }

    pub fn operate(&self, operation: C::Op) {
        if let Some(projection) = self.projection() {
            projection.operate(operation);
        }
    }

    pub fn project<T>(&self, project: impl Fn(&C) -> T + 'static) -> ReadSignal<T>
    where
        T: Clone + Default + PartialEq + 'static,
    {
        let project = Rc::new(project);
        let read = create_signal(T::default());
        let id = self.id;
        let editor = self.editor;
        create_binding(move || {
            let Some(block) = id.get() else {
                read.set(T::default());
                return;
            };
            let project = Rc::clone(&project);
            let inner = editor
                .content_of::<C>(block)
                .project(move |content| project(content));
            create_binding(move || read.set(inner.get()));
        });
        read.read_only()
    }
}

impl<R: Root + 'static> RelatedContent<Document<R>>
where
    Document<R>: be_block_content::LiveEdit + Clone + Default,
{
    /// `ContentProjection::keyed` of the block followed, empty without one.
    pub fn keyed<M: 'static, T>(
        &self,
        owner: ObjectId,
        field: FieldRef<M, List<T>>,
    ) -> KeyedStore<ObjectId, Rc<T>>
    where
        T: Model + PartialEq + 'static,
    {
        let items = KeyedStore::new();
        let id = self.id;
        let editor = self.editor;
        create_binding(move || match id.get() {
            Some(block) => {
                let content = editor.content_of::<Document<R>>(block);
                content.keep_items(owner, field, items);
            }
            None => items.reconcile_owned([]),
        });
        items
    }

    pub fn field<M: 'static, F>(&self, object: ObjectId, field: FieldRef<M, F>) -> ReadSignal<F>
    where
        F: ReadWhole + Clone + Default + PartialEq + 'static,
    {
        let read = create_signal(F::default());
        let id = self.id;
        let editor = self.editor;
        create_binding(move || {
            let Some(block) = id.get() else {
                read.set(F::default());
                return;
            };
            let inner = editor.content_of::<Document<R>>(block).field(object, field);
            create_binding(move || read.set(inner.get()));
        });
        read.read_only()
    }
}
