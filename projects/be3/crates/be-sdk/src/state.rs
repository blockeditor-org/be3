use be_lib_stable_hash::HashMap;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::hash::Hash;
use std::rc::{Rc, Weak};

#[must_use = "dropping a subscription unsubscribes its callback"]
pub struct Subscription(Option<Box<dyn FnOnce()>>);

impl Subscription {
    pub(crate) fn new(cancel: impl FnOnce() + 'static) -> Self {
        Self(Some(Box::new(cancel)))
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(cancel) = self.0.take() {
            cancel();
        }
    }
}

/// What is watched, and by how many: each holds it for as long as it keeps the `Subscription`
/// `hold` gave it. What was heard of one is forgotten as `take_changed` is acted on, not as its
/// last watch goes: one watched again before then is not told what it heard already.
pub(crate) struct Counted<K> {
    held: Rc<RefCell<BTreeMap<K, usize>>>,
    /// What is watched changed since `take_changed`.
    changed: Rc<Cell<bool>>,
}

impl<K> Default for Counted<K> {
    fn default() -> Self {
        Self {
            held: Rc::default(),
            changed: Rc::default(),
        }
    }
}

impl<K: Clone + Ord + 'static> Counted<K> {
    pub(crate) fn hold(&self, key: K) -> Subscription {
        let mut held = self.held.borrow_mut();
        let count = held.entry(key.clone()).or_insert_with(|| {
            self.changed.set(true);
            0
        });
        *count += 1;
        let (held, changed) = (Rc::clone(&self.held), Rc::clone(&self.changed));
        Subscription::new(move || {
            let mut watched = held.borrow_mut();
            let count = watched.get_mut(&key).expect("held until its last watch");
            *count -= 1;
            if *count == 0 {
                watched.remove(&key);
                changed.set(true);
            }
        })
    }

    /// Holds `key` for good.
    pub(crate) fn keep(&self, key: K) {
        self.held.borrow_mut().entry(key).or_insert_with(|| {
            self.changed.set(true);
            1
        });
    }

    /// An answer about `key` came and is kept, in case `key` is held again before `take_changed`
    /// is acted on: one nothing holds has that done, which forgets it if nothing does by then.
    pub(crate) fn heard(&self, key: &K) {
        if !self.holds(key) {
            self.changed.set(true);
        }
    }

    pub(crate) fn holds(&self, key: &K) -> bool {
        self.held.borrow().contains_key(key)
    }

    pub(crate) fn keys(&self) -> Vec<K> {
        self.held.borrow().keys().cloned().collect()
    }

    pub(crate) fn take_changed(&self) -> bool {
        self.changed.replace(false)
    }
}

type Held<K, F> = HashMap<K, Vec<(u64, Rc<F>)>>;

pub(crate) struct Callbacks<K, F: ?Sized> {
    held: Rc<RefCell<(u64, Held<K, F>)>>,
}

impl<K, F: ?Sized> Default for Callbacks<K, F> {
    fn default() -> Self {
        Self {
            held: Rc::new(RefCell::new((0, HashMap::default()))),
        }
    }
}

impl<K: Clone + Eq + Hash + 'static, F: ?Sized + 'static> Callbacks<K, F> {
    pub(crate) fn add(&self, key: K, run: Rc<F>) -> Subscription {
        let id = {
            let mut held = self.held.borrow_mut();
            let id = held.0;
            held.0 += 1;
            held.1.entry(key.clone()).or_default().push((id, run));
            id
        };
        let held = Rc::downgrade(&self.held);
        Subscription::new(move || {
            let Some(held) = held.upgrade() else {
                return;
            };
            let mut held = held.borrow_mut();
            let Some(runs) = held.1.get_mut(&key) else {
                return;
            };
            let gone = runs.iter().position(|(run, _)| *run == id);
            let gone = gone.map(|at| runs.remove(at));
            if runs.is_empty() {
                held.1.remove(&key);
            }
            // What it held may hold a callback of these.
            drop(held);
            drop(gone);
        })
    }

    /// The callbacks of `keys` to run, in the order they were set, but for one that another run
    /// before it dropped.
    pub(crate) fn of<'a>(
        &self,
        keys: impl IntoIterator<Item = &'a K>,
    ) -> Box<dyn Iterator<Item = Rc<F>>> {
        let held = self.held.borrow();
        let mut runs: Vec<(u64, Weak<F>)> = keys
            .into_iter()
            .filter_map(|key| held.1.get(key))
            .flatten()
            .map(|(id, run)| (*id, Rc::downgrade(run)))
            .collect();
        runs.sort_by_key(|(id, _)| *id);
        runs.dedup_by_key(|(id, _)| *id);
        Box::new(runs.into_iter().filter_map(|(_, run)| run.upgrade()))
    }

    pub(crate) fn all(&self) -> Box<dyn Iterator<Item = Rc<F>>> {
        self.of(&self.keys())
    }

    pub(crate) fn keys(&self) -> Vec<K> {
        self.held.borrow().1.keys().cloned().collect()
    }
}

/// Flags raised by every change the host pushes, each held by one frame loop that
/// takes it down when it reads the host. Raising one costs no allocation, since
/// the host changes often.
#[derive(Default)]
pub(crate) struct ChangeFlags(RefCell<Vec<std::rc::Weak<Cell<bool>>>>);

impl ChangeFlags {
    /// A new flag, raised, so its first frame reads everything.
    pub(crate) fn flag(&self) -> Rc<Cell<bool>> {
        let flag = Rc::new(Cell::new(true));
        let mut flags = self.0.borrow_mut();
        flags.retain(|held| held.strong_count() > 0);
        flags.push(Rc::downgrade(&flag));
        flag
    }

    pub(crate) fn raise(&self) {
        for held in self.0.borrow().iter() {
            if let Some(flag) = held.upgrade() {
                flag.set(true);
            }
        }
    }
}

#[cfg(test)]
mod tests;
