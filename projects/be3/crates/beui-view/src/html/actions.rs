use std::any::Any;
use std::rc::{Rc, Weak};

use crate::actions_host::RunRequested;
use crate::reactive::{KeyAt, KeyEvent, NodeId};
use crate::types::input::KeyChord;
use crate::types::{ActionGroup, KeyPhase, WindowId};

/// The HTML core's side of [`crate::contract::ActionsHost`].
impl crate::contract::ActionsHost for super::Html {
    fn focus_ancestry() -> Vec<NodeId> {
        beui_core_html::focus::focus_ancestry()
    }

    fn in_key_view(_: WindowId) -> bool {
        true
    }

    fn in_one_view(_: WindowId, _: WindowId) -> bool {
        true
    }

    fn window_hosts() -> Vec<(WindowId, WindowId)> {
        Vec::new()
    }

    fn listen_keys(at: KeyAt, phase: KeyPhase, handler: Weak<dyn Fn(KeyEvent) -> bool>) {
        beui_core_html::document::in_document_scope(|| {
            beui_core_html::keys::listen(
                at,
                phase,
                Rc::new(move |event| handler.upgrade().is_some_and(|handler| handler(event))),
            );
        });
    }

    // The HTML core has no action requests to run, so `run` is only held.
    fn register(run: Rc<RunRequested>) -> Rc<dyn Any> {
        Rc::new(run)
    }

    fn publish_actions() -> Box<dyn Fn(Vec<ActionGroup>)> {
        Box::new(|_| {})
    }

    fn watch_focused() -> crate::reactive::ReadSignal<Option<NodeId>> {
        beui_core_html::focus::watch_focused()
    }

    fn watch_window_hosts() -> Option<crate::reactive::ReadSignal<Vec<(WindowId, WindowId)>>> {
        None
    }

    fn intercepted_keys() -> Box<dyn Fn(Vec<KeyChord>)> {
        Box::new(|_| {})
    }

    fn in_document_scope(run: Box<dyn FnOnce()>) {
        beui_core_html::document::in_document_scope(run);
    }
}
