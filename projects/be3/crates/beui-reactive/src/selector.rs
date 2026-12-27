use be_lib_stable_hash::{HashMap, HashSet};
use std::cell::RefCell;
use std::hash::Hash;
use std::marker::PhantomData;
use std::rc::Rc;

use crate::arena::{self, Key};
use crate::computation::create_effect;
use crate::memo::{Memo, create_memo};
use crate::runtime::{check_tracked_read, tracking};
use crate::scope::on_cleanup;
use crate::signal::{Get, Node, track};

struct Watched {
    source: Rc<Node>,
    watchers: usize,
}

type Keys<K> = Rc<RefCell<HashMap<K, Watched>>>;

/// One subscriber list per key asked about, so when the source moves only the key that lost
/// it and the key that gained it rerun, rather than every row. Reads are current at once,
/// before effects run. A key is forgotten once nothing reads it. Its notifications stop
/// when its scope is disposed.
pub struct Selector<K, S = K> {
    value: Memo<S>,
    keys: Key,
    of: PhantomData<fn(K)>,
}

/// What a `Selector` reads its keys from: the one selected, a set of them, or what says something of
/// each of many.
pub trait Selection<K>: PartialEq + 'static {
    fn holds(&self, key: &K) -> bool;

    /// Hands `changed` each key that only one of the two holds, or that they say different things of.
    fn differing(&self, other: &Self, changed: impl FnMut(&K));
}

impl<K: Eq + 'static> Selection<K> for K {
    fn holds(&self, key: &K) -> bool {
        self == key
    }

    fn differing(&self, other: &Self, mut changed: impl FnMut(&K)) {
        if self != other {
            changed(self);
            changed(other);
        }
    }
}

impl<K: Eq + Hash + 'static> Selection<K> for HashSet<K> {
    fn holds(&self, key: &K) -> bool {
        self.contains(key)
    }

    fn differing(&self, other: &Self, changed: impl FnMut(&K)) {
        self.symmetric_difference(other).for_each(changed);
    }
}

pub fn create_selector<K: Clone + Eq + Hash + 'static>(
    source: impl FnMut() -> K + 'static,
) -> Selector<K> {
    create_set_selector::<K, K>(source)
}

/// A `Selector` of a set of keys, or another `Selection` of many: one that is put in or taken out
/// reruns alone.
pub fn create_set_selector<K: Clone + Eq + Hash + 'static, S: Selection<K>>(
    mut source: impl FnMut() -> S + 'static,
) -> Selector<K, S> {
    let keys: Keys<K> = Rc::new(RefCell::new(HashMap::default()));
    let value = {
        let keys = keys.clone();
        create_memo(move |previous: Option<&S>| {
            let next = source();
            if let Some(previous) = previous {
                previous.differing(&next, |key| notify(&keys, key));
            }
            next
        })
    };
    create_effect(move || value.track());
    Selector {
        value,
        keys: arena::insert_owned(keys),
        of: PhantomData,
    }
}

fn notify<K: Eq + Hash>(keys: &Keys<K>, key: &K) {
    let source = keys.borrow().get(key).map(|watched| watched.source.clone());
    if let Some(source) = source {
        source.changed();
    }
}

impl<K, S> Clone for Selector<K, S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, S> Copy for Selector<K, S> {}

impl<K: Clone + Eq + Hash + 'static, S: Selection<K>> Selector<K, S> {
    /// Subscribes to `key` alone, never to the source.
    #[track_caller]
    pub fn is_selected(&self, key: &K) -> bool {
        self.of(key, |selection| selection.holds(key))
    }

    /// What `read` reads of `key` in the source, subscribing to `key` alone: it must read nothing
    /// of another key, as it would not hear of that one.
    #[track_caller]
    pub fn of<R>(&self, key: &K, read: impl FnOnce(&S) -> R) -> R {
        check_tracked_read::<Self>();
        let read = self.value.with_untracked(read);
        self.watch(key);
        read
    }

    /// Whether the key that `key` reads is selected, following both.
    pub fn memo(&self, key: impl Fn() -> K + 'static) -> Memo<bool> {
        let selector = *self;
        create_memo(move || selector.is_selected(&key()))
    }

    fn keys(&self) -> Keys<K> {
        arena::get(self.keys).expect("selector used after the scope that owns it was disposed")
    }

    fn watch(&self, key: &K) {
        if !tracking() {
            return;
        }
        let keys = self.keys();
        let source = {
            let mut keys = keys.borrow_mut();
            let watched = keys.entry(key.clone()).or_insert_with(|| Watched {
                source: Rc::new(Node::default()),
                watchers: 0,
            });
            watched.watchers += 1;
            watched.source.clone()
        };
        track(source);
        let key = key.clone();
        on_cleanup(move || {
            let mut keys = keys.borrow_mut();
            let Some(watched) = keys.get_mut(&key) else {
                return;
            };
            watched.watchers -= 1;
            if watched.watchers == 0 {
                keys.remove(&key);
            }
        });
    }

    #[cfg(test)]
    pub(crate) fn watched_keys(&self) -> usize {
        self.keys().borrow().len()
    }
}
