use std::cell::Cell;
use std::marker::PhantomData;
use std::ptr::null_mut;

use crate::document::Document;

/// The document `with_document` gives: where it lies, and whether a caller holds it now.
#[derive(Clone, Copy)]
struct Lent {
    document: *mut Document,
    held: bool,
}

thread_local! {
    static LENT: Cell<Lent> = const {
        Cell::new(Lent {
            document: null_mut(),
            held: false,
        })
    };
}

/// Puts back what was lent before it, however the code it stands for ends.
struct Restore(Lent);

impl Drop for Restore {
    fn drop(&mut self) {
        LENT.set(self.0);
    }
}

/// Holds the document it lends mutably, so that only what `with_document` gives reaches it.
pub(crate) struct DocumentGuard<'a> {
    _outer: Restore,
    zone: Option<::beui_reactive::ZoneGuard>,
    _document: PhantomData<&'a mut Document>,
}

impl DocumentGuard<'_> {
    /// Whether the document wasn't lent already when this lent it.
    pub(crate) fn installed(&self) -> bool {
        self.zone.is_some()
    }
}

/// Lends `document` to `with_document` until the guard goes, where it lies: moving it into place
/// and back for each of a frame's calls cost more than what most of them do. What a caller of
/// `with_document` holds is lent on the same way, before anything that may call it again.
pub(crate) fn install(document: &mut Document) -> DocumentGuard<'_> {
    let zone = document.zone();
    let lent = Lent {
        document,
        held: false,
    };
    let outer = LENT.replace(lent);
    let mut guard = DocumentGuard {
        _outer: Restore(outer),
        zone: None,
        _document: PhantomData,
    };
    if outer.document != lent.document {
        guard.zone = Some(::beui_reactive::enter_zone(zone));
    }
    guard
}

pub fn enter<R>(document: &mut Document, f: impl FnOnce() -> R) -> R {
    let (result, installed) = enter_holding_removals(document, f);
    if installed {
        document.drain_removals();
    }
    result
}

pub(crate) fn enter_holding_removals<R>(
    document: &mut Document,
    f: impl FnOnce() -> R,
) -> (R, bool) {
    let context = document.reactive_scope().context();
    let guard = install(document);
    let result = context.run(f);
    let installed = guard.installed();
    drop(guard);
    (result, installed)
}

pub(crate) fn run_in<R>(document: &mut Document, f: impl FnOnce(&mut Document) -> R) -> R {
    enter(document, || with_document(f))
}

pub fn with_reactive_scope<R>(document: &mut Document, f: impl FnOnce() -> R) -> R {
    enter(document, f)
}

#[track_caller]
pub fn with_document<R>(f: impl FnOnce(&mut Document) -> R) -> R {
    try_with_document(f).expect(
        "with_document called with no document installed; call it from build(), an event \
         handler or one of the document's effects, or wrap it in with_reactive_scope",
    )
}

#[track_caller]
pub fn try_with_document<R>(f: impl FnOnce(&mut Document) -> R) -> Option<R> {
    let lent = LENT.get();
    if lent.document.is_null() {
        return None;
    }
    // Two of them at once would be undefined behaviour, so every build checks.
    assert!(
        !lent.held,
        "with_document called while a caller of it holds the document; what it runs of others is \
         run in Document::lend"
    );
    LENT.set(Lent { held: true, ..lent });
    let _lent = Restore(lent);
    // The guard that lent it holds it mutably, and nobody else has it from here.
    // unsafe(memory)
    Some(f(unsafe { &mut *lent.document }))
}

pub fn type_events(events: Vec<beui_types::Input>) {
    with_document(|document| {
        if let Some(context) = document.context() {
            context.software_keyboard().type_events(events);
        }
    });
}

pub fn request_typed_paste() {
    with_document(|document| {
        if let Some(context) = document.context() {
            context.requests().request_typed_paste();
        }
    });
}

pub fn toggle_keyboard() {
    with_document(|document| {
        if let Some(context) = document.context() {
            context.software_keyboard().toggle();
        }
    });
}

pub fn close_keyboard() {
    with_document(|document| {
        if let Some(context) = document.context() {
            context.software_keyboard().close();
        }
    });
}

pub fn last_pointer() -> Option<beui_types::PointerSample> {
    try_with_document(|document| document.input.last_pointer).flatten()
}
