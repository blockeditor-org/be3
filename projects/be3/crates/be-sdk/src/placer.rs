use be_sdk_api::shell_types::{ChildCreation, ShellMessage};
use be_sdk_api::{BlockParent, BlockPick, ChildId, DialogAnswer};

use crate::Editor;

/// What placed the editor as a dialog, as the dialog tells it.
#[derive(Clone, Copy)]
pub struct Placer(Editor);

impl Placer {
    pub fn of(editor: Editor) -> Self {
        Self(editor)
    }

    pub fn answer_pick(&self, answer: BlockPick) {
        if !self.0.host().picked.replace(true) {
            self.0.host().tell(ShellMessage::Picked(answer));
            self.0.host().changed();
        }
    }

    pub fn show_card(&self, card: bool) {
        self.0.host().card.set(card);
    }

    pub fn commit_child(&self, child: ChildId, parent: BlockParent, name: Option<String>) {
        self.0.host().tell(ShellMessage::CommitChild(ChildCreation {
            child,
            parent,
            name,
        }));
        self.0.host().changed();
    }

    pub fn close(&self, answer: DialogAnswer) {
        self.0.host().close_dialog(answer);
    }
}
