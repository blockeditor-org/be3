use beui_view::reactive::{Get, Set, Signal, StoredCell, create_signal, on_cleanup};

/// What the parts of a root tell it while each is built, in the order they were built.
pub(crate) struct Registered<T: 'static> {
    held: Signal<Vec<(u64, T)>>,
    next: StoredCell<u64>,
}

impl<T: 'static> Clone for Registered<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static> Copy for Registered<T> {}

impl<T: Clone + 'static> Registered<T> {
    pub(crate) fn new() -> Self {
        Self {
            held: create_signal(Vec::new()),
            next: StoredCell::new(0),
        }
    }

    /// Holds `value` until the part calling this is gone.
    pub(crate) fn add(self, value: T) {
        let key = self.next.get();
        self.next.set(key + 1);
        self.held.update(|held| held.push((key, value)));
        on_cleanup(move || {
            if self.held.is_alive() {
                self.held.update(|held| held.retain(|(of, _)| *of != key));
            }
        });
    }

    pub(crate) fn any(self) -> bool {
        self.held.with(|held| !held.is_empty())
    }

    pub(crate) fn last(self) -> Option<T> {
        self.held
            .with(|held| held.last().map(|(_, value)| value.clone()))
    }

    pub(crate) fn all(self) -> Vec<T> {
        self.held
            .with(|held| held.iter().map(|(_, value)| value.clone()).collect())
    }
}
