use be_lib_stable_hash::HashMap;
use be_sdk_beui::be_block_content::ViewStateKind;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::{Editor, EditorExt};
use uuid::Uuid;

/// What the view keeps of each container (`ViewStateHandle::of`), as it changes here or in
/// another editor of the view.
pub(crate) struct KeptByContainer<K: 'static> {
    editor: Editor,
    /// What is chosen while the view isn't read, which it may never be.
    early: Signal<HashMap<Uuid, K>>,
}

impl<K> Clone for KeptByContainer<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for KeptByContainer<K> {}

impl<K: ViewStateKind + Clone> KeptByContainer<K> {
    pub(crate) fn new(editor: Editor) -> Self {
        Self {
            editor,
            early: create_signal(HashMap::default()),
        }
    }

    pub(crate) fn of(&self, container: Uuid) -> Option<K> {
        let kept = self.editor.view_state().of(container).get();
        kept.ok()
            .flatten()
            .or_else(|| self.early.with(|early| early.get(&container).cloned()))
    }

    pub(crate) fn each(&self) -> HashMap<Uuid, K> {
        let mut each = self.early.get();
        each.extend(self.editor.view_state().each().unwrap_or_default());
        each
    }

    pub(crate) fn set(&self, container: Uuid, value: K) {
        let view = self.editor.view_state().of(container);
        view.set(Some(value.clone()));
        if view.get_untracked().ok().flatten().as_ref() != Some(&value) {
            self.early.update(|early| early.insert(container, value));
        }
    }
}
