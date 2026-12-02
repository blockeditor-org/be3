//! What an open layer tells its content and the overlays around it: its presence (open, modal,
//! and kept while a face animates out) and `OverlaysWithin`. Policy, so it lives here: the base
//! `Overlay` only shows its content while told to.

use beui_view::reactive::{
    Get, Memo, Set, Signal, StoredCell, create_effect, create_memo, create_signal, on_cleanup,
    provide_context, untrack, use_context,
};

/// Hears whether any overlay opened beneath where it is provided is open, other than an
/// `Inert` one (a tooltip): whatever provides it can then stay put while a menu or popover opened
/// from inside it is up, as a dock's hidden band stays out while a bar in it has one open. One
/// made inside another's reach counts as one open overlay in it while any of its own is open, so
/// the outer one hears everything beneath it however they nest.
#[derive(Clone, Copy)]
pub struct OverlaysWithin(Signal<usize>);

impl OverlaysWithin {
    pub fn new() -> Self {
        let within = Self(create_signal(0));
        if let Some(outer) = use_context::<Self>() {
            outer.follow(create_memo(move || within.any()));
        }
        within
    }

    /// Whether one is open, tracked.
    pub fn any(self) -> bool {
        self.0.get() > 0
    }

    pub(crate) fn follow(self, open: Memo<bool>) {
        let counted = StoredCell::new(false);
        let count = move |open: bool| {
            if counted.replace(open) != open && self.0.is_alive() {
                self.0.update(|count| match open {
                    true => *count += 1,
                    false => *count = count.saturating_sub(1),
                });
            }
        };
        create_effect(move || {
            let open = open.get();
            untrack(|| count(open));
        });
        on_cleanup(move || count(false));
    }
}

impl Default for OverlaysWithin {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
pub struct OverlayPresence {
    open: Memo<bool>,
    modal: Memo<bool>,
    lingering: Signal<Vec<Memo<bool>>>,
}

impl OverlayPresence {
    pub(crate) fn new(open: Memo<bool>, modal: Memo<bool>) -> Self {
        Self {
            open,
            modal,
            lingering: create_signal(Vec::new()),
        }
    }

    pub(crate) fn modality(self) -> Modality {
        Modality(self.modal)
    }

    pub(crate) fn shown(self) -> Memo<bool> {
        create_memo(move || {
            // What lingers belongs to content that goes when the overlay closes, so a memo
            // from content already gone counts for nothing.
            self.open.get()
                || self.lingering.with(|lingering| {
                    lingering
                        .iter()
                        .any(|showing| showing.is_alive() && showing.get())
                })
        })
    }

    pub fn open(self) -> Memo<bool> {
        self.open
    }

    /// Provides this presence, and whether it is modal, to the overlay's content; a `Kept` in
    /// the content reads it as the rest of the content does.
    pub(crate) fn provide(self) {
        provide_context(self);
        provide_context(self.modality());
    }

    pub fn linger_while(self, showing: Memo<bool>) {
        self.lingering.update(|lingering| lingering.push(showing));
    }

    /// Forgets what lingered for content that has gone: what a `Kept` keeps registered goes on
    /// lingering each time it closes.
    pub(crate) fn prune(self) {
        self.lingering
            .update(|lingering| lingering.retain(Memo::is_alive));
    }
}

pub fn use_overlay_presence() -> Option<OverlayPresence> {
    use_context::<OverlayPresence>()
}

#[derive(Clone, Copy)]
pub struct Modality(pub Memo<bool>);

pub fn use_modal() -> Memo<bool> {
    let held = use_context::<Modality>();
    create_memo(move || held.is_some_and(|Modality(modal)| modal.get()))
}
