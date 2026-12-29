use be_sdk_api::shell_types::{ChildCreation, ShellMessage};
use be_sdk_api::{BlockParent, BlockPick, ChildId, DialogAnswer};

use crate::EditorHost;

/// What placed the editor as a dialog, as the dialog tells it.
#[derive(Clone)]
pub struct Placer(EditorHost);

impl Placer {
    pub fn of(host: EditorHost) -> Self {
        Self(host)
    }

    pub fn answer_pick(&self, answer: BlockPick) {
        if !self.0.picked.replace(true) {
            self.0.tell(ShellMessage::Picked(answer));
            self.0.changed();
        }
    }

    pub fn show_card(&self, card: bool) {
        self.0.card.set(card);
    }

    pub fn commit_child(&self, child: ChildId, parent: BlockParent, name: Option<String>) {
        self.0.tell(ShellMessage::CommitChild(ChildCreation {
            child,
            parent,
            name,
        }));
        self.0.changed();
    }

    pub fn close(&self, answer: DialogAnswer) {
        self.0.tell(ShellMessage::CloseDialog(answer));
        self.0.changed();
    }
}
