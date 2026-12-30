use std::rc::Rc;

use beui::reactive::*;
use uuid::Uuid;

use be_block_content::Root;
use be_block_content::be_block_model::{Document, FieldRef, List, Model, ObjectId, ReadWhole};

use crate::{ContentProjection, Editor, EditorExt, Objects};

/// The content of a block that may be another later, as one a setting or a field names: with none,
/// and until it arrives, it reads as the default.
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
    /// The content of the block `id` names, as `editor` reads it.
    pub fn following(editor: Editor, id: Memo<Option<Uuid>>) -> Self {
        Self {
            editor,
            id,
            marker: std::marker::PhantomData,
        }
    }

    fn projection(&self) -> Option<ContentProjection<C>> {
        let block = self.id.get_untracked()?;
        Some(self.editor.content_signal(block))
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
        self.each(move |content| {
            let project = Rc::clone(&project);
            content.project(move |content| project(content))
        })
    }

    /// What `read` makes of each block followed in its turn.
    fn each<T>(&self, read: impl Fn(ContentProjection<C>) -> Memo<T> + 'static) -> ReadSignal<T>
    where
        T: Clone + Default + PartialEq + 'static,
    {
        let (id, editor) = (self.id, self.editor);
        let value = create_signal(T::default());
        create_binding(move || match id.get() {
            None => value.set(T::default()),
            Some(block) => {
                let inner = read(editor.content_signal(block));
                create_binding(move || value.set(inner.get()));
            }
        });
        value.read_only()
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
                let content = editor.content_signal::<Document<R>>(block);
                content.keep_items(owner, field, items);
            }
            None => items.reconcile_owned([]),
        });
        items
    }

    pub fn objects<M: 'static, T>(
        &self,
        owner: ObjectId,
        field: FieldRef<M, List<T>>,
    ) -> ReadSignal<Objects<T>>
    where
        T: Model + 'static,
    {
        self.each(move |content| content.objects(owner, field))
    }

    pub fn field<M: 'static, F>(&self, object: ObjectId, field: FieldRef<M, F>) -> ReadSignal<F>
    where
        F: ReadWhole + Clone + Default + PartialEq + 'static,
    {
        self.each(move |content| content.field(object, field))
    }
}
