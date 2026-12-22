//! What a document does with actions: the hooks that run the actions a frame asks for, the
//! groups its action registry publishes outside it, and which window hosts which, which those
//! hooks are given.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use beui_reactive::{Get, Set};
use beui_types::{NodeId, WindowId};

use crate::context::Context;

/// Runs the actions the frame's `Actions::pending` ask for, given the focus path and
/// which window hosts which.
pub type ActionsHook = dyn Fn(&Context, &[NodeId], &[(WindowId, WindowId)]);

/// The actions a document describes outside itself, as its action registry last published them
/// (from a reactive effect, whenever the list or a field of it changes), handed to the
/// document's context (`Actions::every_document_action`).
#[derive(Default)]
pub struct PublishedActions {
    document: Cell<u32>,
    groups: RefCell<Vec<beui_types::ActionGroup>>,
    changed: Cell<bool>,
    context: RefCell<Option<Context>>,
}

impl PublishedActions {
    /// Hands the groups to the document's context at once, so a frame whose effects change
    /// them carries them; before the document's first frame, that frame does.
    pub fn publish(&self, groups: Vec<beui_types::ActionGroup>) {
        match self.context.borrow().as_ref() {
            Some(context) => {
                context.actions().set_document(self.document.get(), &groups);
                context.request_repaint();
            }
            None => self.changed.set(true),
        }
        *self.groups.borrow_mut() = groups;
    }
}

/// What a document does with actions (`Document::actions`).
pub struct DocumentActions {
    hooks: RefCell<Vec<Weak<ActionsHook>>>,
    published: Rc<PublishedActions>,
    hosts: ::beui_reactive::OwnedSignal<Vec<(WindowId, WindowId)>>,
    /// The layers' generation `hosts` was last read at.
    hosts_generation: Cell<Option<u64>>,
}

impl DocumentActions {
    pub(crate) fn new() -> Self {
        Self {
            hooks: RefCell::new(Vec::new()),
            published: Rc::default(),
            hosts: ::beui_reactive::OwnedSignal::new(Vec::new()),
            hosts_generation: Cell::new(None),
        }
    }

    /// Registers `hook` to run the actions a frame asks for, while it is held.
    pub fn register(&self, hook: Weak<ActionsHook>) {
        self.hooks.borrow_mut().push(hook);
    }

    /// Where the document's action registry publishes its groups.
    pub fn published(&self) -> Rc<PublishedActions> {
        Rc::clone(&self.published)
    }

    /// The hooks still held, the gone ones forgotten.
    pub(crate) fn live_hooks(&self) -> Vec<Rc<ActionsHook>> {
        let mut hooks = self.hooks.borrow_mut();
        hooks.retain(|hook| hook.strong_count() > 0);
        hooks.iter().filter_map(Weak::upgrade).collect()
    }

    /// Which window hosts which (`Document::window_hosts`), as it changes.
    pub fn watch_window_hosts(&self) -> ::beui_reactive::ReadSignal<Vec<(WindowId, WindowId)>> {
        self.hosts.read_only()
    }

    /// Whether the layers moved on from `generation` since the hosts were last read.
    pub(crate) fn hosts_moved_since(&self, generation: u64) -> bool {
        self.hosts_generation.replace(Some(generation)) != Some(generation)
    }

    pub(crate) fn set_hosts(&self, hosts: Vec<(WindowId, WindowId)>) {
        if self.hosts.read_only().with_untracked(|held| *held != hosts) {
            self.hosts.set(hosts);
        }
    }

    /// At the document's first frame, publishes to its context from then on.
    pub(crate) fn attach(&self, document: u32, ctx: &Context) {
        if self.published.context.borrow().is_none() {
            self.published.document.set(document);
            self.published.context.replace(Some(ctx.clone()));
        }
    }

    /// As the document goes: its context forgets its groups, and hears of no more.
    pub(crate) fn detach(&self, document: u32) {
        if let Some(context) = self.published.context.take() {
            context.actions().forget_document(document);
        }
    }

    /// Hands `ctx` the groups published before the document had a context.
    pub(crate) fn hand_changed_to(&self, document: u32, ctx: &Context) {
        if self.published.changed.take() {
            ctx.actions()
                .set_document(document, &self.published.groups.borrow());
        }
    }
}
