use be_lib_stable_hash::{HashMap, HashSet};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::hash::Hash;
use std::rc::Rc;

use crate::runtime::as_flush_ends;
use crate::scope::Scope;
use crate::signal::{Get, OwnedSignal, ReadSignal, Set};
use crate::stored::{OwnedStored, Stored, store};

mod views;

pub use views::SortedItem;
use views::{Change, Notify};

struct Inner<K: 'static, V: 'static> {
    keys: OwnedSignal<Vec<K>>,
    entries: RefCell<HashMap<K, OwnedSignal<V>>>,
    /// The items dropped since the last flush, freed as the next one ends: a handle to one reads
    /// what it was until then, as a row reads it that goes in the same flush.
    dropped: RefCell<HashMap<K, OwnedSignal<V>>>,
    #[allow(clippy::type_complexity)] // each view watching the list, with the id that removes it
    views: RefCell<Vec<(u64, Rc<dyn Notify<K, V>>)>>,
    next_view: Cell<u64>,
    /// How many changes the running `batch` told the views of.
    told: Cell<Option<usize>>,
}

/// How many changes a batch tells the views of one at a time, each costing them the move of what
/// they keep in order; past it they read every item again, once.
const TOLD_ONE_BY_ONE: usize = 64;

impl<K: 'static, V: 'static> Inner<K, V> {
    fn watched(&self) -> bool {
        !self.views.borrow().is_empty()
    }

    fn notify(&self, change: &Change<'_, K, V>) {
        if let Some(told) = self.told.get() {
            self.told.set(Some(told + 1));
            if told == TOLD_ONE_BY_ONE {
                self.each_view(|view| view.outdate());
            }
        }
        self.each_view(|view| view.changed(change));
    }

    fn each_view(&self, run: impl Fn(&dyn Notify<K, V>)) {
        let views: Vec<_> = self
            .views
            .borrow()
            .iter()
            .map(|(_, view)| view.clone())
            .collect();
        for view in views {
            run(&*view);
        }
    }
}

/// One signal per item plus a signal of the order, for a list whose rows bind to their own
/// item. `get(&key)` stays the same handle across reconciles, which is why `ForEach` takes
/// keys: key rows by identity, since a key that changes with the content rebuilds the row
/// and loses its focus and caret. Each key is there once. An item removed wakes what read it,
/// and its handle reads what it was until the flush ends, when its signal is freed. One put back
/// before then has the same signal, and one put back later another: a reader that outlives the
/// item asks the store for it each time (`try_get`).
pub struct KeyedStore<K: 'static, V: 'static> {
    inner: Stored<Inner<K, V>>,
}

impl<K: 'static, V: 'static> Clone for KeyedStore<K, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: 'static, V: 'static> Copy for KeyedStore<K, V> {}

impl<K: 'static, V: 'static> PartialEq for KeyedStore<K, V> {
    fn eq(&self, other: &Self) -> bool {
        self.inner == other.inner
    }
}

impl<K: 'static, V: 'static> Eq for KeyedStore<K, V> {}

impl<K: Clone + Eq + Hash + 'static, V: Clone + PartialEq + 'static> Default for KeyedStore<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

fn empty<K: 'static, V: 'static>() -> Inner<K, V> {
    Inner {
        keys: OwnedSignal::new(Vec::new()),
        entries: RefCell::new(HashMap::default()),
        dropped: RefCell::new(HashMap::default()),
        views: RefCell::new(Vec::new()),
        next_view: Cell::new(0),
        told: Cell::new(None),
    }
}

pub struct OwnedKeyedStore<K: 'static, V: 'static> {
    store: KeyedStore<K, V>,
    _inner: OwnedStored<Inner<K, V>>,
}

impl<K: Clone + Eq + Hash + 'static, V: Clone + PartialEq + 'static> Default
    for OwnedKeyedStore<K, V>
{
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Clone + Eq + Hash + 'static, V: Clone + PartialEq + 'static> OwnedKeyedStore<K, V> {
    pub fn new() -> Self {
        let inner = OwnedStored::new(empty());
        Self {
            store: KeyedStore {
                inner: inner.handle(),
            },
            _inner: inner,
        }
    }
}

impl<K: 'static, V: 'static> OwnedKeyedStore<K, V> {
    pub fn handle(&self) -> KeyedStore<K, V> {
        self.store
    }
}

impl<K: 'static, V: 'static> std::ops::Deref for OwnedKeyedStore<K, V> {
    type Target = KeyedStore<K, V>;

    fn deref(&self) -> &KeyedStore<K, V> {
        &self.store
    }
}

impl<K: Clone + Eq + Hash + 'static, V: Clone + PartialEq + 'static> KeyedStore<K, V> {
    pub fn new() -> Self {
        Self {
            inner: store(empty()),
        }
    }

    /// The order. Read it with `with` rather than `get` to avoid cloning the list.
    pub fn keys(&self) -> ReadSignal<Vec<K>> {
        self.inner.with(|inner| inner.keys.read_only())
    }

    pub fn try_get(&self, key: &K) -> Option<ReadSignal<V>> {
        self.inner.with(|inner| {
            inner
                .entries
                .borrow()
                .get(key)
                .map(|entry| entry.read_only())
        })
    }

    pub fn get(&self, key: &K) -> ReadSignal<V> {
        self.try_get(key)
            .expect("keyed store has no item under this key")
    }

    pub fn contains(&self, key: &K) -> bool {
        self.inner
            .with(|inner| inner.entries.borrow().contains_key(key))
    }

    pub fn tracked_keys(&self) -> usize {
        self.inner.with(|inner| inner.entries.borrow().len())
    }

    /// Writes only items whose value differs (cloning only those), the order only when it
    /// differs, and forgets keys that are gone.
    pub fn reconcile<'a>(&self, items: impl IntoIterator<Item = (K, &'a V)>)
    where
        V: 'a,
    {
        self.reconcile_each(
            items
                .into_iter()
                .map(|(key, value)| (key, Cow::Borrowed(value))),
        );
    }

    pub fn reconcile_owned(&self, items: impl IntoIterator<Item = (K, V)>) {
        self.reconcile_each(
            items
                .into_iter()
                .map(|(key, value)| (key, Cow::Owned(value))),
        );
    }

    fn reconcile_each<'a>(&self, items: impl Iterator<Item = (K, Cow<'a, V>)>)
    where
        V: 'a,
    {
        self.batch(|| {
            let mut keys = Vec::new();
            let mut inserted = 0;
            for (key, value) in items {
                inserted += usize::from(self.write(&key, value));
                keys.push(key);
            }
            self.set_keys(keys, inserted);
        });
    }

    /// Runs `write`, whose many changes the views take in at once.
    pub fn batch(&self, write: impl FnOnce()) {
        let inner = self.inner.value();
        let outer = inner.told.replace(Some(0));
        write();
        inner.told.set(outer);
    }

    /// Puts the items in the order of `keys`, each held already, and forgets those not among
    /// them.
    pub fn arrange(&self, keys: Vec<K>) {
        self.set_keys(keys, 0);
    }

    pub fn set(&self, key: K, value: V) {
        if self.write(&key, Cow::Owned(value)) {
            self.inner.value().keys.update(|keys| keys.push(key));
        }
    }

    pub fn update<R>(&self, key: &K, f: impl FnOnce(&mut V) -> R) -> Option<R> {
        let mut value = self.try_get(key)?.get_untracked();
        let result = f(&mut value);
        self.write(key, Cow::Owned(value));
        Some(result)
    }

    pub fn remove(&self, key: &K) {
        let inner = self.inner.value();
        let Some(entry) = inner.entries.borrow_mut().remove(key) else {
            return;
        };
        inner.keys.update(|keys| {
            if let Some(at) = keys.iter().position(|held| held == key) {
                keys.remove(at);
            }
        });
        if inner.watched() {
            entry.with_untracked(|old| inner.notify(&Change::Removed(key, old)));
        }
        self.drop_items([(key.clone(), entry)]);
    }

    fn drop_items(&self, items: impl IntoIterator<Item = (K, OwnedSignal<V>)>) {
        let inner = self.inner.value();
        let mut waits = !inner.dropped.borrow().is_empty();
        for (key, entry) in items {
            entry.leave();
            inner.dropped.borrow_mut().insert(key, entry);
            if !std::mem::replace(&mut waits, true) {
                let held = self.inner;
                as_flush_ends(move || {
                    held.try_with(|inner| inner.dropped.take());
                });
            }
        }
    }

    fn write(&self, key: &K, value: Cow<'_, V>) -> bool {
        let inner = self.inner.value();
        let entry = inner.entries.borrow().get(key).map(|entry| entry.handle());
        match entry {
            Some(entry) => {
                if !entry.with_untracked(|current| *current == *value) {
                    let old =
                        entry.update(|current| std::mem::replace(current, value.into_owned()));
                    if inner.watched() {
                        entry.with_untracked(|new| inner.notify(&Change::Updated(key, &old, new)));
                    }
                }
                false
            }
            None => {
                let dropped = inner.dropped.borrow_mut().remove(key);
                let entry = match dropped {
                    Some(entry) => {
                        entry.stay();
                        entry.set(value.into_owned());
                        entry
                    }
                    None => OwnedSignal::new(value.into_owned()),
                };
                let handle = entry.handle();
                inner.entries.borrow_mut().insert(key.clone(), entry);
                if inner.watched() {
                    handle.with_untracked(|new| inner.notify(&Change::Inserted(key, new)));
                }
                true
            }
        }
    }

    fn set_keys(&self, keys: Vec<K>, inserted: usize) {
        let inner = self.inner.value();
        if inner.keys.with_untracked(|current| *current == keys) {
            return;
        }
        debug_assert!(
            keys.iter().collect::<HashSet<_>>().len() == keys.len(),
            "a keyed store holds one item under each key: tell repeats apart (`numbered`)"
        );
        let watched = inner.watched();
        let (removed, reordered) = {
            let mut entries = inner.entries.borrow_mut();
            inner.keys.with_untracked(|old| {
                let same = |(one, other): &(&K, &K)| one == other;
                let start = old.iter().zip(&keys).take_while(same).count();
                let end = (old[start..].iter().rev())
                    .zip(keys[start..].iter().rev())
                    .take_while(same)
                    .count();
                let (old, new) = (&old[start..old.len() - end], &keys[start..keys.len() - end]);
                let retained: HashSet<&K> = new.iter().collect();
                let removed: Vec<(K, OwnedSignal<V>)> = old
                    .iter()
                    .filter(|key| !retained.contains(key))
                    .filter_map(|key| entries.remove_entry(key))
                    .collect();
                let reordered = watched
                    && match (inserted, end) {
                        (1.., 1..) => true,
                        _ => {
                            let kept = old.iter().filter(|key| retained.contains(key));
                            !new[..new.len() - inserted].iter().eq(kept)
                        }
                    };
                (removed, reordered)
            })
        };
        if watched {
            for (key, entry) in &removed {
                entry.with_untracked(|old| inner.notify(&Change::Removed(key, old)));
            }
        }
        inner.keys.set_unconditionally(keys);
        self.drop_items(removed);
        if reordered {
            inner
                .keys
                .with_untracked(|keys| inner.notify(&Change::Reordered(keys)));
        }
    }
}

/// Pairs each key with its occurrence, so a repeated key gets a row per appearance,
/// matched in order.
pub fn numbered<K: Clone + Hash + Eq>(keys: Vec<K>) -> Vec<(K, usize)> {
    let mut seen: HashMap<K, usize> = HashMap::default();
    keys.into_iter()
        .map(|key| {
            let occurrence = seen.entry(key.clone()).or_insert(0);
            let nth = *occurrence;
            *occurrence += 1;
            (key, nth)
        })
        .collect()
}

/// Per-key values each built in a detached scope of its own, kept across updates of the
/// list and disposed when `retain` drops the key.
pub struct KeyedItems<K, V> {
    build: Box<dyn Fn(K, usize) -> V>,
    entries: RefCell<HashMap<(K, usize), (V, Scope)>>,
    mapped: RefCell<(Vec<K>, Vec<V>)>,
}

impl<K: Clone + Hash + Eq + 'static, V: Clone + 'static> KeyedItems<K, V> {
    pub fn new(build: impl Fn(K) -> V + 'static) -> Self {
        Self::numbered(move |key, _| build(key))
    }

    /// Like `new`, with `build` also handed which repeat of its key it builds: 0 for the first
    /// time a key appears in the keys mapped, 1 for the second, and so on.
    pub fn numbered(build: impl Fn(K, usize) -> V + 'static) -> Self {
        Self {
            build: Box::new(build),
            entries: RefCell::new(HashMap::default()),
            mapped: RefCell::new((Vec::new(), Vec::new())),
        }
    }

    pub fn get(&self, key: &K) -> Option<V> {
        self.entries
            .borrow()
            .get(&(key.clone(), 0))
            .map(|(value, _)| value.clone())
    }

    pub fn entry(&self, key: K) -> V {
        if let Some(value) = self.get(&key) {
            return value;
        }
        let built = self.build_scoped(key.clone(), 0);
        let value = built.0.clone();
        self.entries.borrow_mut().insert((key, 0), built);
        self.forget_mapped();
        value
    }

    /// `entry`, then flushes the new entry's own effects at once (`ScopeContext::flush_owned`),
    /// for building a subtree during layout.
    pub fn entry_owned(&self, key: K) -> V {
        if let Some(value) = self.get(&key) {
            return value;
        }
        let built = self.build_scoped(key.clone(), 0);
        let value = built.0.clone();
        let scope = built.1.context();
        self.entries.borrow_mut().insert((key, 0), built);
        self.forget_mapped();
        scope.flush_owned();
        value
    }

    fn build_scoped(&self, key: K, repeat: usize) -> (V, Scope) {
        let scope = Scope::detached();
        let built = scope.context().run(|| (self.build)(key, repeat));
        (built, scope)
    }

    fn forget_mapped(&self) {
        *self.mapped.borrow_mut() = (Vec::new(), Vec::new());
    }

    pub fn retain(&self, keys: &[K]) -> Vec<V> {
        self.forget_mapped();
        let kept: HashSet<&K> = keys.iter().collect();
        let dropped: Vec<(K, usize)> = self
            .entries
            .borrow()
            .keys()
            .filter(|(key, _)| !kept.contains(key))
            .cloned()
            .collect();
        drop(kept);
        let mut removed = Vec::with_capacity(dropped.len());
        let mut scopes = Vec::with_capacity(dropped.len());
        {
            let mut entries = self.entries.borrow_mut();
            for key in dropped {
                if let Some((value, scope)) = entries.remove(&key) {
                    removed.push(value);
                    scopes.push(scope);
                }
            }
        }
        drop(scopes);
        removed
    }

    pub fn map(&self, keys: Vec<K>) -> Mapping<K, V> {
        if let Some(mapping) = self.append(&keys) {
            return mapping;
        }
        let mut entries = self.entries.borrow_mut();
        let mut next = HashMap::with_capacity_and_hasher(keys.len(), Default::default());
        let mut mapped = Vec::with_capacity(keys.len());
        for numbered in numbered(keys.clone()) {
            let entry = match entries.remove(&numbered) {
                Some(entry) => entry,
                None => self.build_scoped(numbered.0.clone(), numbered.1),
            };
            mapped.push(entry.0.clone());
            next.insert(numbered, entry);
        }
        let gone = std::mem::replace(&mut *entries, next);
        *self.mapped.borrow_mut() = (keys, mapped.clone());
        Mapping {
            items: mapped,
            gone,
        }
    }

    fn append(&self, keys: &[K]) -> Option<Mapping<K, V>> {
        let mut held = self.mapped.borrow_mut();
        let (before, values) = &mut *held;
        let added = keys.strip_prefix(before.as_slice())?;
        let mut entries = self.entries.borrow_mut();
        let mut fresh: HashSet<&K> = HashSet::default();
        if !added
            .iter()
            .all(|key| fresh.insert(key) && !entries.contains_key(&(key.clone(), 0)))
        {
            return None;
        }
        for key in added {
            let entry = self.build_scoped(key.clone(), 0);
            values.push(entry.0.clone());
            entries.insert((key.clone(), 0), entry);
        }
        before.extend_from_slice(added);
        Some(Mapping {
            items: values.clone(),
            gone: HashMap::default(),
        })
    }
}

pub struct Mapping<K, V> {
    items: Vec<V>,
    gone: HashMap<(K, usize), (V, Scope)>,
}

impl<K, V: Clone> Mapping<K, V> {
    pub fn items(&self) -> &[V] {
        &self.items
    }

    pub fn commit(self, write: impl FnOnce(Vec<V>, Vec<V>)) {
        let Mapping { items, gone } = self;
        let removed = gone.values().map(|(item, _)| item.clone()).collect();
        write(items, removed);
        drop(gone);
    }
}
