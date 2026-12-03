//! What a driver asks a running program through its context, and how it answers: where a
//! point hits, the components under it, overflows, whether input is automated, and the
//! actions it publishes and is asked to run.

use std::cell::{Cell, RefCell};

use beui_types::{ActionGroup, Pos2, WindowId};

pub(crate) struct DriveQueries {
    pub(crate) hit_query: Cell<Option<Pos2>>,
    pub(crate) hit_answers: RefCell<Vec<String>>,
    pub(crate) comps_query: Cell<Option<bool>>,
    pub(crate) comps_answers: RefCell<Vec<String>>,
    pub(crate) overflows: RefCell<Vec<(WindowId, String)>>,
    pub(crate) overflows_wanted: Cell<bool>,
    pub(crate) automated: Cell<bool>,
    pub(crate) actions: RefCell<Vec<ActionGroup>>,
    pub(crate) document_actions: RefCell<Vec<(u32, Vec<ActionGroup>)>>,
    pub(crate) actions_version: Cell<u64>,
    pub(crate) action_requests: RefCell<Vec<(Option<WindowId>, String)>>,
}

impl DriveQueries {
    pub(crate) fn new() -> Self {
        Self {
            hit_query: Cell::new(None),
            hit_answers: RefCell::new(Vec::new()),
            comps_query: Cell::new(None),
            comps_answers: RefCell::new(Vec::new()),
            overflows: RefCell::new(Vec::new()),
            overflows_wanted: Cell::new(false),
            automated: Cell::new(false),
            actions: RefCell::new(Vec::new()),
            document_actions: RefCell::new(Vec::new()),
            actions_version: Cell::new(0),
            action_requests: RefCell::new(Vec::new()),
        }
    }
}
