//! What a driver asks a running program through its context (`Context::drive`), and how it
//! answers: where a point hits, the components under it, overflows, whether input is
//! automated, the frames and messages it holds back (`drive hurry`, `drive present late`,
//! `drive hold`), and the actions it publishes and is asked to run. The holds are honoured only
//! while automated.

use std::cell::{Cell, RefCell};

use beui_types::{ActionGroup, Pos2, WindowId};

pub(crate) struct DriveState {
    pub(crate) hit_query: Cell<Option<Pos2>>,
    pub(crate) hit_answers: RefCell<Vec<String>>,
    pub(crate) comps_query: Cell<Option<bool>>,
    pub(crate) comps_answers: RefCell<Vec<String>>,
    pub(crate) overflows: RefCell<Vec<(WindowId, String)>>,
    pub(crate) overflows_wanted: Cell<bool>,
    pub(crate) automated: Cell<bool>,
    /// A driver asked for frames at the display's pace, not as fast as they settle.
    pub(crate) unhurried: Cell<bool>,
    pub(crate) presents_late: Cell<bool>,
    /// The program of its own whose messages a driver holds back.
    pub(crate) held: RefCell<Option<String>>,
    pub(crate) actions: RefCell<Vec<ActionGroup>>,
    pub(crate) document_actions: RefCell<Vec<(u32, Vec<ActionGroup>)>>,
    pub(crate) actions_version: Cell<u64>,
    pub(crate) action_requests: RefCell<Vec<(Option<WindowId>, String)>>,
}

impl DriveState {
    pub(crate) fn new() -> Self {
        Self {
            hit_query: Cell::new(None),
            hit_answers: RefCell::new(Vec::new()),
            comps_query: Cell::new(None),
            comps_answers: RefCell::new(Vec::new()),
            overflows: RefCell::new(Vec::new()),
            overflows_wanted: Cell::new(false),
            automated: Cell::new(false),
            unhurried: Cell::new(false),
            presents_late: Cell::new(false),
            held: RefCell::new(None),
            actions: RefCell::new(Vec::new()),
            document_actions: RefCell::new(Vec::new()),
            actions_version: Cell::new(0),
            action_requests: RefCell::new(Vec::new()),
        }
    }
}
