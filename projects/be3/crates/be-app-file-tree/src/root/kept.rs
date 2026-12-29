use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_beui::be_block_content::ViewStateKind;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::{Editor, EditorExt};
use uuid::Uuid;

/// What the view keeps of each container (`ViewStateHandle::of`), as it changes here or in
/// another editor of the view.
pub(crate) struct KeptByContainer<K: 'static> {
    editor: Editor,
    /// What is chosen while the view can't be read is kept here alone.
    kept: Signal<HashMap<Uuid, K>>,
}

impl<K> Clone for KeptByContainer<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for KeptByContainer<K> {}

impl<K: ViewStateKind + Clone> KeptByContainer<K> {
    pub(crate) fn new(editor: Editor) -> Self {
        let view = editor.view_state::<K>();
        let kept = create_linked_signal(move || view.each().unwrap_or_default());
        Self { editor, kept }
    }

    pub(crate) fn of(&self, container: Uuid) -> Option<K> {
        self.kept.with(|kept| kept.get(&container).cloned())
    }

    /// Every container that is kept as one `which` answers for.
    pub(crate) fn which(&self, which: impl Fn(&K) -> bool) -> HashSet<Uuid> {
        self.kept.with(|kept| {
            let of = kept.iter().filter(|(_, kept)| which(kept));
            of.map(|(id, _)| *id).collect()
        })
    }

    pub(crate) fn set(&self, container: Uuid, value: Option<K>) {
        if untrack(|| self.of(container)) == value {
            return;
        }
        let view = self.editor.view_state().of(container);
        view.set(value.clone());
        self.kept.update(|kept| match value {
            Some(value) => kept.insert(container, value),
            None => kept.remove(&container),
        });
    }
}
