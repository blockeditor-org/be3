use std::any::Any;
use std::rc::{Rc, Weak};

use beui_core::context::Context;
use beui_core::document::ActionsHook;

use crate::actions_host::RunRequested;
use crate::reactive::{KeyAt, KeyEvent, NodeId, Set};
use crate::types::input::KeyChord;
use crate::types::{ActionGroup, KeyPhase, WindowId};
use beui_core::current::with_document;

/// The native core's side of [`crate::contract::ActionsHost`].
impl crate::contract::ActionsHost for super::Native {
    fn focus_ancestry() -> Vec<NodeId> {
        with_document(|document| document.focus_ancestry())
    }

    fn in_key_view(window: WindowId) -> bool {
        with_document(|document| document.window_in_key_view(window))
    }

    fn in_one_view(one: WindowId, other: WindowId) -> bool {
        with_document(|document| document.windows_in_one_view(one, other))
    }

    fn window_hosts() -> Vec<(WindowId, WindowId)> {
        with_document(|document| document.window_hosts())
    }

    fn listen_keys(at: KeyAt, phase: KeyPhase, handler: Weak<dyn Fn(KeyEvent) -> bool>) {
        with_document(|document| document.keys().listen(at, phase, true, handler, None));
    }

    fn register(run: Rc<RunRequested>) -> Rc<dyn Any> {
        let hook: Rc<ActionsHook> = Rc::new(move |context: &Context, path: &[NodeId]| {
            for ran in run(&context.actions().pending(), path) {
                context.actions().ran(&ran);
            }
        });
        with_document(|document| document.actions().register(Rc::downgrade(&hook)));
        Rc::new(hook)
    }

    fn publish_actions() -> Box<dyn Fn(Vec<ActionGroup>)> {
        let published = with_document(|document| document.actions().published());
        Box::new(move |groups| published.publish(groups))
    }

    fn watch_focused() -> crate::reactive::ReadSignal<Option<NodeId>> {
        with_document(|document| document.input().watch_focused())
    }

    fn watch_window_hosts() -> Option<crate::reactive::ReadSignal<Vec<(WindowId, WindowId)>>> {
        Some(with_document(|document| {
            document.actions().watch_window_hosts()
        }))
    }

    fn intercepted_keys() -> Box<dyn Fn(Vec<KeyChord>)> {
        let writer = with_document(|document| document.input().intercepted_keys_writer());
        Box::new(move |chords| writer.set(chords))
    }

    fn in_document_scope(run: Box<dyn FnOnce()>) {
        let scope = with_document(|document| document.reactive_scope().context());
        scope.run(run);
    }
}
