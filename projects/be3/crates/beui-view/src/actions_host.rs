//! What the action registry asks of the document it runs in, answered by the core this build
//! chose (`crate::contract::ActionsHost`): the action registry reaches a document only through
//! these.

use std::any::Any;
use std::rc::{Rc, Weak};

use crate::contract::{ActionsHost, Active};
use crate::reactive::{KeyAt, KeyEvent, NodeId, ReadSignal};
use crate::types::input::KeyChord;
use crate::types::{ActionGroup, KeyPhase, WindowId};

/// Runs the actions asked for by id (`Actions::request_in`), each in the window it names,
/// given the focus path, and answers the ids it ran.
pub type RunRequested = dyn Fn(&[(Option<WindowId>, String)], &[NodeId]) -> Vec<String>;

/// The focused node and its ancestors, innermost first.
pub fn focus_ancestry() -> Vec<NodeId> {
    Active::focus_ancestry()
}

/// Whether `window` is of the view that has the keyboard: an editor's page and its tool bars,
/// each a window of its own, are one.
pub fn in_key_view(window: WindowId) -> bool {
    Active::in_key_view(window)
}

/// Whether both windows are of one view (`in_key_view`).
pub fn in_one_view(one: WindowId, other: WindowId) -> bool {
    Active::in_one_view(one, other)
}

/// Which window hosts which, as (hosted, host) pairs.
pub fn window_hosts() -> Vec<(WindowId, WindowId)> {
    Active::window_hosts()
}

/// The focused node, as it changes.
pub fn watch_focused() -> ReadSignal<Option<NodeId>> {
    Active::watch_focused()
}

/// Which window hosts which, as it changes; None where the core has no such windows.
pub fn watch_window_hosts() -> Option<ReadSignal<Vec<(WindowId, WindowId)>>> {
    Active::watch_window_hosts()
}

/// Listens for keys at `at` in `phase` for as long as `handler` lives.
pub fn listen_keys(at: KeyAt, phase: KeyPhase, handler: Weak<dyn Fn(KeyEvent) -> bool>) {
    Active::listen_keys(at, phase, handler);
}

/// Registers `run` to run the actions the document is asked for, as long as what it answers is held.
pub fn register(run: Rc<RunRequested>) -> Rc<dyn Any> {
    Active::register(run)
}

/// A function that publishes this frame's action groups to the document.
pub fn publish_actions() -> Box<dyn Fn(Vec<ActionGroup>)> {
    Active::publish_actions()
}

/// A function that sets the key chords the document takes before anything focused sees them.
pub fn intercepted_keys() -> Box<dyn Fn(Vec<KeyChord>)> {
    Active::intercepted_keys()
}

/// Runs `run` in the document's reactive scope.
pub fn in_document_scope(run: Box<dyn FnOnce()>) {
    Active::in_document_scope(run);
}
