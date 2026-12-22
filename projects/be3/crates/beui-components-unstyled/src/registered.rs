use beui_view::reactive::{
    Get, NodeId, NodeRef, Set, Signal, StoredCell, component_node, create_signal, on_cleanup,
    sort_in_document_order,
};

/// What the parts of a root tell it while each is built, in document order.
pub(crate) struct Registered<T: 'static> {
    held: Signal<Vec<(u64, NodeRef, T)>>,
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
        let node = component_node();
        self.held.update(|held| held.push((key, node, value)));
        on_cleanup(move || {
            if self.held.is_alive() {
                self.held.update(|held| held.retain(|(of, ..)| *of != key));
            }
        });
    }

    pub(crate) fn any(self) -> bool {
        self.held.with(|held| !held.is_empty())
    }

    pub(crate) fn last(self) -> Option<T> {
        self.all().pop()
    }

    pub(crate) fn all(self) -> Vec<T> {
        let mut held = self.held.get();
        if held.len() > 1 {
            let mut order: Vec<NodeId> =
                held.iter().filter_map(|(_, at, _)| at.try_get()).collect();
            sort_in_document_order(&mut order);
            held.sort_by_cached_key(|(_, at, _)| {
                order.iter().position(|node| at.try_get() == Some(*node))
            });
        }
        held.into_iter().map(|(.., value)| value).collect()
    }
}

/// Whether a part is placed in its root: how many of them are built.
#[derive(Clone, Copy)]
pub(crate) struct Placed(Signal<usize>);

impl Placed {
    pub(crate) fn new() -> Self {
        Self(create_signal(0))
    }

    /// Counts the part calling this until it is gone.
    pub(crate) fn add(self) {
        self.0.update(|count| *count += 1);
        on_cleanup(move || {
            if self.0.is_alive() {
                self.0.update(|count| *count -= 1);
            }
        });
    }

    pub(crate) fn any(self) -> bool {
        self.0.get() > 0
    }
}
