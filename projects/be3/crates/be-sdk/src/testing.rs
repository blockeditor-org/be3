//! What a test runs an editor with, in its host's place.

use uuid::Uuid;

pub use crate::graph::GraphCommand;
pub use crate::host::{Host, HostContent, ReplacedContent, SentToPeers, ShownPresence};
use crate::{Creation, Editor, OwnedEditor};

/// Opens an editor of `block`, whose host is `host`.
pub fn open(host: &Host, block: Uuid) -> OwnedEditor {
    OwnedEditor::open(host.clone(), block)
}

/// The host of `editor`.
pub fn host(editor: Editor) -> Host {
    editor.host()
}

/// The dialog that makes a block from `template`, whose host is `host`: open while the editor is.
pub fn creation(host: &Host, template: &str) -> (Creation, OwnedEditor) {
    let editor = open(host, Uuid::nil());
    (Creation::new(*editor, template), editor)
}
