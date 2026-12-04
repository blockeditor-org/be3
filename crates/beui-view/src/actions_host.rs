//! What the action registry asks of the document it runs in, answered by the core this build
//! chose (`crate::contract::ActionsHost`): the action registry reaches a document only through
//! these.

use std::any::Any;
use std::rc::{Rc, Weak};

use crate::contract::{Active, ActionsHost};
use crate::reactive::{KeyAt, KeyEvent, NodeId, ReadSignal};
use crate::types::input::KeyChord;
use crate::types::{ActionGroup, KeyPhase, WindowId};

/// Runs the actions asked for by id (`Context::request_action_in`), each in the window it names,
/// given the focus path and which window hosts which, and answers the ids it ran.
pub type RunRequested =
    dyn Fn(&[(Option<WindowId>, String)], &[NodeId], &[(WindowId, WindowId)]) -> Vec<String>;

pub fn focus_ancestry() -> Vec<NodeId> {
    Active::focus_ancestry()
}

pub fn key_window() -> Option<WindowId> {
    Active::key_window()
}

pub fn window_hosts() -> Vec<(WindowId, WindowId)> {
    Active::window_hosts()
}

pub fn watch_focused() -> ReadSignal<Option<NodeId>> {
    Active::watch_focused()
}

pub fn watch_window_hosts() -> Option<ReadSignal<Vec<(WindowId, WindowId)>>> {
    Active::watch_window_hosts()
}

pub fn listen_keys(at: KeyAt, phase: KeyPhase, handler: Weak<dyn Fn(KeyEvent) -> bool>) {
    Active::listen_keys(at, phase, handler);
}

pub fn register(run: Rc<RunRequested>) -> Rc<dyn Any> {
    Active::register(run)
}

pub fn publish_actions() -> Box<dyn Fn(Vec<ActionGroup>)> {
    Active::publish_actions()
}

pub fn intercepted_keys() -> Box<dyn Fn(Vec<KeyChord>)> {
    Active::intercepted_keys()
}

pub fn in_document_scope(run: Box<dyn FnOnce()>) {
    Active::in_document_scope(run);
}
