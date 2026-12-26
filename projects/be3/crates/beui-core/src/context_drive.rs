//! What a driver asks a running program through its context (`Context::drive`), and how it
//! answers: where a point hits, the components under it, overflows, whether input is
//! automated, and the frames and messages it holds back (`drive hurry`, `drive present
//! late`, `drive hold`). The holds are honoured only while automated.

use std::cell::{Cell, RefCell};

use beui_types::{Pos2, WindowId};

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
    /// A driver waits for the program (`Drive::waits`).
    pub(crate) waits: Cell<bool>,
    pub(crate) presents_late: Cell<bool>,
    /// A driver holds the program's storage, as a slow disk would (`drive store hold`).
    pub(crate) store_held: Cell<bool>,
    /// A driver holds what the program reads of the clipboard, as a slow platform would
    /// (`drive pastes hold`).
    pub(crate) pastes_held: Cell<bool>,
    /// The program of its own whose messages a driver holds back.
    pub(crate) held: RefCell<Option<String>>,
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
            waits: Cell::new(false),
            presents_late: Cell::new(false),
            store_held: Cell::new(false),
            pastes_held: Cell::new(false),
            held: RefCell::new(None),
        }
    }
}
