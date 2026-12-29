//! What an editor keeps in its view block (projects/be3/guides/blocks/workspaces.md, View state).

use std::marker::PhantomData;

use be_block_content::{EditorViewContent, StateKey, ViewState, ViewStateKind};
use be_lib_stable_hash::HashMap;
use std::cell::Cell;

use beui::reactive::*;
use uuid::Uuid;

use crate::content::ContentProjection;
use crate::{Editor, EditorExt};

/// The `K` kept in the editor's view block (`EditorExt::view_state`): one, or one of each block
/// (`of`).
pub struct ViewStateHandle<K> {
    editor: Editor,
    of: Option<Uuid>,
    kind: PhantomData<fn() -> K>,
}

impl<K> Clone for ViewStateHandle<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for ViewStateHandle<K> {}

impl<K: ViewStateKind> ViewStateHandle<K> {
    pub(super) fn new(editor: Editor) -> Self {
        Self {
            editor,
            of: None,
            kind: PhantomData,
        }
    }

    /// The `K` of `block`, for a kind that is kept by block: each is written by itself, so
    /// editors that share the view, or two devices, lose nothing of another block's. A view
    /// keeps a kind of so many blocks (`KEPT_BY_BLOCK`), those written last.
    pub fn of(self, block: Uuid) -> Self {
        Self {
            of: Some(block),
            ..self
        }
    }

    /// The `K` kept of each block (`of`), tracked, as `get` reads one; what cannot be read is
    /// left out.
    pub fn each(&self) -> Ready<HashMap<Uuid, K>> {
        match self.editor.view_block() {
            Some(block) => self
                .view(block)?
                .read(|view| view.root().by_block().collect()),
            None => Ok(HashMap::default()),
        }
    }

    fn view(&self, block: Uuid) -> Ready<ContentProjection<EditorViewContent>> {
        let view = self.editor.content_signal::<EditorViewContent>(block);
        view.ready().map_err(|pending| match pending {
            Pending::Failed(error) => {
                Pending::Failed(format!("the view block cannot be read: {error}"))
            }
            loading => loading,
        })?;
        Ok(view)
    }

    /// The value kept, tracked: `Loading` until the view block is read, `Ok(None)` when nothing
    /// is kept or the editor has no view block, and `Failed` when what is kept cannot be read
    /// (or the view block cannot). Most callers start afresh on `Failed` and write over it, as
    /// `keep` does; one whose state is worth recovering by a later build (the shell's layout)
    /// keeps it until the person resets it.
    pub fn get(&self) -> Ready<Option<K>> {
        match self.editor.view_block() {
            Some(block) => self.get_in(block),
            None => Ok(None),
        }
    }

    /// The value kept in the view block `block`, another's, as `get` reads the editor's own.
    pub fn get_in(&self, block: Uuid) -> Ready<Option<K>> {
        let view = self.view(block)?;
        let key = StateKey {
            kind: K::ID,
            of: self.of,
        };
        super::state(self.editor).kept_in(&view, key).with(|kept| {
            kept.as_ref()
                .map(ViewState::decode)
                .transpose()
                .map_err(Pending::Failed)
        })
    }

    pub fn get_untracked(&self) -> Ready<Option<K>> {
        untrack(|| self.get())
    }

    /// Keeps `value` (none removes it), unless it is what is kept already: `get` reads it from
    /// here on. Write on every change: what moves on every frame is folded as it is sent
    /// (`Editor::set_view_state`), so no caller debounces it.
    pub fn set(&self, value: Option<K>) {
        self.editor.set_view_state(self.of, value.as_ref());
    }

    /// Puts back what is kept and then keeps what is shown: calls `restore` once, with what is
    /// kept the first time it is read (nothing when it cannot be read), and from then on writes
    /// `current()` whenever what it reads changes.
    pub fn keep(
        &self,
        restore: impl FnOnce(Option<K>) + 'static,
        current: impl Fn() -> K + 'static,
    ) {
        let handle = *self;
        let restored = create_signal(false);
        let restore = Cell::new(Some(restore));
        create_binding(move || {
            if restored.get_untracked() {
                return;
            }
            let kept = match handle.get() {
                Ok(kept) => kept,
                Err(Pending::Loading) => return,
                Err(Pending::Failed(_)) => None,
            };
            if let Some(restore) = restore.take() {
                untrack(|| restore(kept));
            }
            restored.set(true);
        });
        create_effect(move || {
            if !restored.get() {
                return;
            }
            let value = current();
            untrack(|| handle.set(Some(value)));
        });
    }
}
