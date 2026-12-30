//! What a test runs an editor with, in its host's place.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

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

/// What makes a block from `template`, whose host is `host`: open while the editor is.
pub fn creation(host: &Host, template: &str) -> (Creation, OwnedEditor) {
    let editor = open(host, Uuid::nil());
    (Creation::new(*editor, template), editor)
}

/// What `made` answers, which waits on nothing.
pub fn at_once<T>(made: impl Future<Output = T>) -> T {
    match pin!(made).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(made) => made,
        Poll::Pending => panic!("it waits on something"),
    }
}
