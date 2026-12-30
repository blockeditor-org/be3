use be_lib_stable_hash::HashMap;
use be_sdk_beui::be_block_content::ViewStateKind;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::{Editor, EditorExt};
use uuid::Uuid;

/// What the view keeps of each container (`ViewStateHandle::of`), as it changes here or in
/// another editor of the view.
pub(crate) struct KeptByContainer<K: 'static> {
    editor: Editor,
    /// What is chosen where the view cannot be read, which is kept no longer than the files show.
    unkept: Signal<HashMap<Uuid, K>>,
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
            unkept: create_signal(HashMap::default()),
        }
    }

    pub(crate) fn of(&self, container: Uuid) -> Option<K> {
        let kept = self.editor.view_state().of(container).get();
        kept.ok()
            .flatten()
            .or_else(|| self.unkept.with(|unkept| unkept.get(&container).cloned()))
    }

    pub(crate) fn each(&self) -> HashMap<Uuid, K> {
        let mut each = self.unkept.get();
        each.extend(self.editor.view_state().each().unwrap_or_default());
        each
    }

    /// Does nothing while the view is loading: what is shown then is not what was kept, which a
    /// choice made from it must not replace.
    pub(crate) fn set(&self, container: Uuid, value: K) {
        let view = self.editor.view_state().of(container);
        if view.get_untracked() == Err(Pending::Loading) {
            return;
        }
        view.set(Some(value.clone()));
        if view.get_untracked().ok().flatten().as_ref() != Some(&value) {
            self.unkept.update(|unkept| unkept.insert(container, value));
        }
    }
}
