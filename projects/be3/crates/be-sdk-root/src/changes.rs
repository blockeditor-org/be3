//! What the root keeps between its frames: how it stands to its apps (`Children::settle`), the
//! layers it shows and what it says of them. Whoever changes something any of these reads marks
//! that (`changed`), and each is made anew only once something was. An app's new picture alone
//! marks nothing: its layer names the surface it draws to, whatever that shows.

use std::cell::{Cell, Ref, RefCell, RefMut};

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

/// What a settle or the layers shown go by. Whoever changes it marks that something changed, but for
/// what takes it `quietly`: that changes nothing they go by, or marks it itself where it does.
#[derive(Default)]
pub(crate) struct Marked<T>(RefCell<T>);

impl<T> Marked<T> {
    pub(crate) fn new(held: T) -> Self {
        Self(RefCell::new(held))
    }

    pub(crate) fn borrow(&self) -> Ref<'_, T> {
        self.0.borrow()
    }

    pub(crate) fn borrow_mut(&self) -> RefMut<'_, T> {
        changed();
        self.0.borrow_mut()
    }

    pub(crate) fn quietly(&self) -> RefMut<'_, T> {
        self.0.borrow_mut()
    }
}

/// Whether what was made for `K` still stands: nothing `changed` since, and it is made for the same.
pub(crate) struct Standing<K>(Option<(u64, K)>);

impl<K> Default for Standing<K> {
    fn default() -> Self {
        Self(None)
    }
}

impl<K: PartialEq + Clone> Standing<K> {
    /// Whether what was last made still stands for `key`. One that does not is taken to be made
    /// anew now: what changes while it is made has the next one made again.
    pub(crate) fn stands(&mut self, key: &K) -> bool {
        let now = changes();
        let stands = (self.0.as_ref()).is_some_and(|(at, held)| *at == now && held == key);
        if !stands {
            self.0 = Some((now, key.clone()));
        }
        stands
    }
}

/// What was made from what the root's apps and children say, until something `changed`.
pub struct Kept<T> {
    standing: Standing<()>,
    made: Option<T>,
}

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self {
            standing: Standing::default(),
            made: None,
        }
    }
}

impl<T> Kept<T> {
    /// What `make` makes: as it last made it while nothing changed since.
    pub fn get(&mut self, make: impl FnOnce() -> T) -> &T {
        if !self.standing.stands(&()) {
            self.made = Some(make());
        }
        self.made.as_ref().expect("made since it last changed")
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
        Surface::Host(_) | Surface::Fill | Surface::Effect => return false,
    };
    DESCRIBED.with_borrow_mut(|described| described.remove(&key))
}
