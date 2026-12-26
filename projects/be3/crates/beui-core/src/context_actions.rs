//! A context's actions: the groups published to its host each frame, each document's groups as
//! it last published them, and the actions a host or driver asks to run (`Context::actions`).

use std::cell::{Cell, RefCell};

use beui_types::{ActionGroup, WindowId};

#[derive(Default)]
pub(crate) struct ActionsState {
    /// The groups published this frame (`Actions::publish`).
    pub(crate) published: RefCell<Vec<ActionGroup>>,
    pub(crate) documents: RefCell<Vec<(u32, Vec<ActionGroup>)>>,
    /// Moves each time a document's groups change.
    pub(crate) version: Cell<u64>,
    pub(crate) requests: RefCell<Vec<(Option<WindowId>, String)>>,
}
