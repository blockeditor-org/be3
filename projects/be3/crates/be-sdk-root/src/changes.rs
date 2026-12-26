//! What the root keeps between its frames: how it stands to its apps (`Children::settle`), the
//! layers it shows and what it says of them. Whoever changes something any of these reads marks
//! that (`changed`), and each is made anew only once something was. An app's new picture alone
//! marks nothing: its layer names the surface it draws to, whatever that shows.

use std::cell::{Cell, RefCell};

use be_lib_layers::Surface;
use be_lib_stable_hash::HashSet;

thread_local! {
    static CHANGES: Cell<u64> = const { Cell::new(0) };
    /// The surfaces whose accessibility tree changed since it was last grafted (`described`), each
    /// by its app's instance, none for one of the root's own, and its id.
    static DESCRIBED: RefCell<HashSet<(Option<u64>, u32)>> = RefCell::default();
}

/// Something changed that a settle or the layers shown go by.
pub fn changed() {
    CHANGES.set(CHANGES.get() + 1);
}

/// How often something they go by changed.
pub(crate) fn changes() -> u64 {
    CHANGES.get()
}

/// What was made from what the root's apps and children say, until something `changed`.
pub struct Kept<T> {
    made: Option<(u64, T)>,
}

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self { made: None }
    }
}

impl<T> Kept<T> {
    /// What `make` makes: as it last made it while nothing changed since.
    pub fn get(&mut self, make: impl FnOnce() -> T) -> &T {
        let now = changes();
        if self.made.as_ref().is_none_or(|(at, _)| *at != now) {
            self.made = Some((now, make()));
        }
        let (_, made) = self.made.as_ref().expect("just made");
        made
    }
}

/// The tree describing `surface` of the app `instance`, or of the root's own with none, changed.
pub(crate) fn described(instance: Option<u64>, surface: u32) {
    DESCRIBED.with_borrow_mut(|described| described.insert((instance, surface)));
}

/// The app `instance`'s surfaces are shown no more.
pub(crate) fn forget_described(instance: u64) {
    DESCRIBED.with_borrow_mut(|described| described.retain(|(of, _)| *of != Some(instance)));
}

/// Whether the tree describing `surface` changed since this was last asked.
pub(crate) fn take_described(surface: Surface) -> bool {
    let key = match surface {
        Surface::Root(surface) => (None, surface),
        Surface::Screen { instance, surface } | Surface::Anchored { instance, surface } => {
            (Some(instance), surface)
        }
        Surface::Host(_) | Surface::Fill => return false,
    };
    DESCRIBED.with_borrow_mut(|described| described.remove(&key))
}
