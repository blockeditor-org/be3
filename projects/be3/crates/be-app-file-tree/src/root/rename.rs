use be_sdk_beui::beui::native::last_pointer;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::{Key, KeyPhase};
use be_sdk_beui::block_menu::rename_block;
use be_sdk_beui::{Editor, EditorExt, LiveExt};
use uuid::Uuid;

use super::history::History;
use super::rows::{RowKey, Tree as FileTree};

#[derive(Clone, Copy)]
pub(crate) struct Renaming {
    editor: Editor,
    tree: FileTree,
    editing: Signal<Option<RowKey>>,
    /// The block just made, whose row is not shown yet.
    pending: Signal<Option<Uuid>>,
    /// The one whose first name is typed.
    first: StoredCell<Option<Uuid>>,
    history: History,
}

impl Renaming {
    pub(crate) fn new(
        editor: Editor,
        tree: FileTree,
        keys: Memo<Vec<RowKey>>,
        history: History,
    ) -> Self {
        let renaming = Self {
            editor,
            tree,
            editing: create_signal(None),
            pending: create_signal(None),
            first: StoredCell::new(None),
            history,
        };
        let (pending, outline) = (renaming.pending, tree.outline());
        let keyboard = editor.has_keyboard();
        create_effect(move || {
            // The picker the block is from may have the keyboard still as its row shows: a field
            // opened then would end at once, as left.
            let Some(id) = pending.get().filter(|_| keyboard.get()) else {
                return;
            };
            let placed: Vec<RowKey> = outline.with(|outline| {
                outline
                    .iter()
                    .filter(|row| row.id == Some(id))
                    .map(|row| row.key.clone())
                    .collect()
            });
            let editable: Vec<RowKey> = placed
                .into_iter()
                .filter(|key| tree.find(key).is_some_and(|row| row.can_edit))
                .collect();
            let shown = keys.with(|keys| keys.iter().find(|key| editable.contains(key)).cloned());
            if let Some(key) = shown {
                // A press that brought the keyboard back is heard after it.
                after_input(move || {
                    if !pending.is_alive() || pending.get_untracked() != Some(id) {
                        return;
                    }
                    match pressing() {
                        true => pending.set(None),
                        false => renaming.start(key),
                    }
                });
            }
        });
        // The files laid over a page close as what was made opens on it.
        let visible = editor.visible().signal();
        create_effect(move || {
            if !visible.get() {
                pending.set(None);
            }
        });
        // Another block taking the keyboard is the person moving on, as is a press in the files
        // that brings it back: a new block's name is no longer asked for once its row shows. A started rename's field ends itself, as
        // left, when its window loses the keyboard.
        create_effect(move || {
            let here = keyboard.get();
            after_input(move || {
                let waits = pending.is_alive() && pending.with_untracked(Option::is_some);
                if waits && (!here || pressing()) {
                    pending.set(None);
                }
            });
        });
        on_key(
            KeyAt::Window,
            KeyPhase::Capture,
            KeyReveal::Focus,
            move |event| {
                let confirms = event
                    .press()
                    .is_some_and(|press| press.pressed && press.key == Key::Enter)
                    && pending.with_untracked(Option::is_some);
                if confirms {
                    pending.set(None);
                }
                confirms
            },
        );
        renaming
    }

    pub(crate) fn editing(&self) -> ReadSignal<Option<RowKey>> {
        self.editing.read_only()
    }

    pub(crate) fn start(&self, key: RowKey) {
        if untrack(|| self.tree.find(&key)).is_some_and(|row| row.can_edit) {
            self.first.set(self.pending.get_untracked());
            self.pending.set(None);
            self.editing.set(Some(key));
        }
    }

    pub(crate) fn rename_when_shown(&self, id: Uuid, parent: Option<Uuid>) {
        let inside = |parent: &Uuid| self.tree.root() != Some(RowKey::Block(vec![*parent]));
        if let Some(parent) = parent.filter(inside) {
            self.tree.toggle(&RowKey::Block(vec![parent]), false);
        }
        self.editing.set(None);
        self.pending.set(Some(id));
    }

    pub(crate) fn rename(&self, key: &RowKey, name: &str) {
        if let RowKey::Block(path) = key
            && let Some(id) = path.last()
        {
            match rename_block(self.editor, *id, name) {
                // It was called nothing to go back to, and says its name itself.
                Some(done) if self.first.get() == Some(*id) => self.history.changed(done.changes),
                Some(done) => self.history.did(done),
                None => {}
            }
        }
        self.finish(key);
    }

    pub(crate) fn finish(&self, key: &RowKey) {
        if self.editing.get_untracked().as_ref() == Some(key) {
            self.editing.set(None);
        }
    }
}

/// Whether a pointer presses in the files now.
fn pressing() -> bool {
    last_pointer().is_some_and(|sample| sample.pointer.is_some())
}
