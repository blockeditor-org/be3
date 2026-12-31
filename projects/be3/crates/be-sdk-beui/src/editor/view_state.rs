//! What an editor keeps in its view block (projects/be3/guides/blocks/workspaces.md, View state).

use std::marker::PhantomData;
use std::rc::Rc;

use be_block_content::{EditorViewContent, StateKey, ViewState, ViewStateKind};
use std::cell::Cell;

use beui::reactive::*;
use uuid::Uuid;

use super::ViewStates;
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
    /// editors that share the view, or two devices, lose nothing of another block's.
    pub fn of(self, block: Uuid) -> Self {
        Self {
            of: Some(block),
            ..self
        }
    }

    /// The `K` kept of each block (`of`), tracked, as `get` reads one; what cannot be read is
    /// left out.
    pub fn each(&self) -> Ready<Vec<(Uuid, K)>> {
        let Some(block) = self.editor.view_block() else {
            return Ok(Vec::new());
        };
        let kept = self.states(block)?.of_kind.entry(K::ID);
        Ok(kept.with(|kept| {
            let each = kept.iter();
            each.filter_map(|(of, state)| Some((*of, state.decode().ok()?)))
                .collect()
        }))
    }

    fn states(&self, block: Uuid) -> Ready<Rc<ViewStates>> {
        let view = self.editor.content_signal::<EditorViewContent>(block);
        view.ready().map_err(|pending| match pending {
            Pending::Failed(error) => {
                Pending::Failed(format!("the view block cannot be read: {error}"))
            }
            loading => loading,
        })?;
        Ok(super::state(self.editor).view_states(&view))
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
        let state = self.states(block)?.asked.entry(StateKey::new::<K>(self.of));
        state.with(|state| {
            let kept = state.as_ref().map(ViewState::decode).transpose();
            kept.map_err(Pending::Failed)
        })
    }

    pub fn get_untracked(&self) -> Ready<Option<K>> {
        untrack(|| self.get())
    }

    /// Keeps `value` (none removes it), unless it is what is kept already: `get` reads it from
    /// here on. Nothing is kept while the view block is not read. Write on every
    /// change: what moves on every frame is folded as it is sent
    /// (`Editor::set_view_state`), so no caller debounces it.
    pub fn set(&self, value: Option<K>) {
        self.editor.set_view_state(self.of, value.as_ref());
    }

    /// Puts back what is kept and then keeps what is shown: calls `restore` once, with what is
    /// kept the first time it is read (nothing when it cannot be read), and from then on writes
    /// `current()` whenever what it reads changes (nothing removes what is kept).
    /// A `Loaded` it is called in waits until that is read, so what is put back is what shows first.
    pub fn keep(
        &self,
        restore: impl FnOnce(Option<K>) + 'static,
        current: impl Fn() -> Option<K> + 'static,
    ) {
        let handle = *self;
        let _ = handle.get_untracked();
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
            untrack(|| handle.set(value));
        });
    }
}
