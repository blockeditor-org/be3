//! What a context publishes to assistive technology and hears back: the documents' fragments,
//! the actions asked of them, whether anything listens, and a dump kept for tests and tools.

use std::cell::{Cell, Ref, RefCell};
use std::rc::Rc;

use accesskit::ActionRequest;
use be_lib_stable_hash::HashSet;
use beui_types::{Rect, Vec2};

use crate::accessibility::Fragment;
use crate::program::accessibility_dump::AccessibilityDump;

#[derive(Default)]
pub(crate) struct Kept {
    pub(crate) dump: AccessibilityDump,
    pub(crate) viewport: Option<Vec2>,
}

/// A context's accessibility (`Context::accessibility`): the fragments its documents publish
/// each frame, the actions asked of them, and the dump a driver keeps.
pub(crate) struct AccessibilityState {
    pub(crate) fragments: RefCell<Vec<Fragment>>,
    pub(crate) actions: RefCell<Vec<ActionRequest>>,
    pub(crate) active: Cell<bool>,
    pub(crate) requested: Cell<bool>,
    pub(crate) known: RefCell<HashSet<u32>>,
    pub(crate) published: RefCell<HashSet<u32>>,
    pub(crate) kept: RefCell<Option<Kept>>,
    pub(crate) parts: RefCell<Rc<[(u64, Rect)]>>,
}

impl AccessibilityState {
    /// Turns building the accessibility tree on or off; off forgets what was published.
    pub(crate) fn set_active(&self, active: bool) {
        self.active.set(active);
        if !active {
            self.reset();
        }
    }

    /// Forgets which documents' trees were published, so each publishes its whole tree again.
    pub(crate) fn reset(&self) {
        self.known.borrow_mut().clear();
        self.published.borrow_mut().clear();
    }

    /// Whether `document`'s whole tree was published since the last reset.
    pub(crate) fn known(&self, document: u32) -> bool {
        self.known.borrow().contains(&document)
    }

    pub(crate) fn set_parts(&self, parts: Rc<[(u64, Rect)]>) {
        let held = self.parts.replace(Rc::clone(&parts));
        if held.is_empty() != parts.is_empty() {
            self.reset();
        }
    }

    /// Whether the accessibility tree is built.
    pub(crate) fn active(&self) -> bool {
        self.active.get()
    }

    /// Whether assistive technology asks for the tree, as set with
    /// `Context::accessibility().set_requested`.
    pub(crate) fn requested(&self) -> bool {
        self.requested.get()
    }

    /// Keeps each frame's accessibility dump for a driver to read (`kept`), or stops.
    pub(crate) fn keep(&self, keep: bool) {
        let mut kept = self.kept.borrow_mut();
        if keep != kept.is_some() {
            *kept = keep.then(Kept::default);
            drop(kept);
            self.reset();
        }
    }

    /// Sets the viewport the kept dump places nodes in.
    pub(crate) fn set_viewport(&self, viewport: Vec2) {
        if let Some(kept) = &mut *self.kept.borrow_mut() {
            kept.viewport = Some(viewport);
        }
    }

    /// The accessibility dump kept from the last frame, while `keep` holds.
    pub(crate) fn kept(&self) -> Option<Ref<'_, AccessibilityDump>> {
        Ref::filter_map(self.kept.borrow(), |kept| {
            kept.as_ref().map(|kept| &kept.dump)
        })
        .ok()
    }

    /// Adds `document`'s fragment to the window's tree this frame. A document is one fragment of
    /// it, published at most once a frame: published twice, its root would be listed twice, a
    /// duplicate child AccessKit rejects.
    pub(crate) fn publish(&self, document: u32, fragment: Fragment) {
        let first = self.published.borrow_mut().insert(document);
        debug_assert!(
            first,
            "document {document} is published twice in one frame: a document is one fragment of the window's tree"
        );
        self.fragments.borrow_mut().push(fragment);
    }

    /// Takes the actions assistive technology asked of `document_id`'s nodes.
    pub(crate) fn take_actions(&self, document_id: u32) -> Vec<ActionRequest> {
        let mut actions = self.actions.borrow_mut();
        let all = std::mem::take(&mut *actions);
        let (matched, remaining) = all.into_iter().partition(|request| {
            crate::accessibility::document_of(request.target_node) == document_id as u64
        });
        *actions = remaining;
        matched
    }

    pub(crate) fn new() -> Self {
        Self {
            fragments: RefCell::new(Vec::new()),
            actions: RefCell::new(Vec::new()),
            active: Cell::new(true),
            requested: Cell::new(false),
            known: RefCell::new(HashSet::default()),
            published: RefCell::new(HashSet::default()),
            kept: RefCell::new(Some(Kept::default())),
            parts: RefCell::new(Rc::from([])),
        }
    }
}
