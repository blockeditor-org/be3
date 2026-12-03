//! What a context publishes to assistive technology and hears back: the documents' fragments,
//! the actions asked of them, whether anything listens, and a dump kept for tests and tools.

use std::cell::{Cell, RefCell};

use accesskit::ActionRequest;
use be_lib_stable_hash::HashSet;
use beui_types::Vec2;

use crate::accessibility::Fragment;
use crate::program::accessibility_dump::AccessibilityDump;

#[derive(Default)]
pub(crate) struct Kept {
    pub(crate) dump: AccessibilityDump,
    pub(crate) viewport: Option<Vec2>,
}

pub(crate) struct ContextAccessibility {
    pub(crate) fragments: RefCell<Vec<Fragment>>,
    pub(crate) actions: RefCell<Vec<ActionRequest>>,
    pub(crate) active: Cell<bool>,
    pub(crate) requested: Cell<bool>,
    pub(crate) known: RefCell<HashSet<u32>>,
    pub(crate) published: RefCell<HashSet<u32>>,
    pub(crate) kept: RefCell<Option<Kept>>,
}

impl ContextAccessibility {
    pub(crate) fn new() -> Self {
        Self {
            fragments: RefCell::new(Vec::new()),
            actions: RefCell::new(Vec::new()),
            active: Cell::new(true),
            requested: Cell::new(false),
            known: RefCell::new(HashSet::default()),
            published: RefCell::new(HashSet::default()),
            kept: RefCell::new(Some(Kept::default())),
        }
    }
}
