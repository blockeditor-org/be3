use std::cell::RefCell;

use crate::core::tree::set_component_state;
use beui_tree::reactive::{Stored, on_cleanup, store};

/// A handle to a component's api once it is built. It is emptied when the component that
/// filled it is gone, as a `NodeRef` is, so a ref kept across a component's rebuilds (a view
/// switched away and back) never hands out an api whose state was disposed.
pub struct ComponentRef<A: 'static>(Stored<RefCell<Filled<A>>>);

/// The api last filled in, and which fill it was: a cleanup empties the ref only if no later
/// fill replaced its own, since a rebuild can fill before the old component is disposed.
struct Filled<A> {
    fill: u64,
    api: Option<A>,
}

impl<A: 'static> Clone for ComponentRef<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A: 'static> Copy for ComponentRef<A> {}

impl<A: Clone + 'static> Default for ComponentRef<A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Clone + 'static> ComponentRef<A> {
    pub fn new() -> Self {
        Self(store(RefCell::new(Filled { fill: 0, api: None })))
    }

    pub fn fill(&self, api: A) {
        if let Some(cell) = self.0.try_value() {
            let fill = {
                let mut filled = cell.borrow_mut();
                filled.fill += 1;
                filled.api = Some(api.clone());
                filled.fill
            };
            let held = self.0;
            on_cleanup(move || {
                held.try_with(|cell| {
                    let mut filled = cell.borrow_mut();
                    if filled.fill == fill {
                        filled.api = None;
                    }
                });
            });
        }
        set_component_state(api);
    }

    pub fn get(&self) -> A {
        self.try_get()
            .expect("component ref read before the component it points at was built")
    }

    pub fn try_get(&self) -> Option<A> {
        self.0.try_with(|cell| cell.borrow().api.clone()).flatten()
    }
}
