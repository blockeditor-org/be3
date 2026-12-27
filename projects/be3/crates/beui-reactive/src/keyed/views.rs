use be_lib_stable_hash::HashMap;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::hash::Hash;
use std::ops::{Add, Sub};
use std::rc::{Rc, Weak};

use super::KeyedStore;
use crate::arena;
use crate::computation::{Computation, State};
use crate::memo::Memo;
use crate::runtime::{Context, leave_component_body};
use crate::scope::on_cleanup;
use crate::signal::{Get, Tracked, Value};

pub(crate) enum Change<'a, K, V> {
    Inserted(&'a K, &'a V),
    Updated(&'a K, &'a V, &'a V),
    Removed(&'a K, &'a V),
    Reordered(&'a [K]),
}

pub(crate) trait Notify<K, V> {
    fn changed(&self, change: &Change<'_, K, V>);

    /// Has the view leave out the changes told from here on, and read every item when next read.
    fn outdate(&self);
}

type Read<'a, K, V> = &'a dyn Fn(&K, &mut dyn FnMut(&V));

trait Derive<K, V>: 'static {
    type Output: Default + PartialEq + 'static;

    fn rebuild(&mut self, keys: &[K], read: Read<'_, K, V>) -> Self::Output;

    /// Takes `change` into `output`. Whether it changed that.
    fn apply(&mut self, change: &Change<'_, K, V>, output: &mut Self::Output) -> bool;
}

/// The memo of a view, whose value a change to one item is written into while nothing else the
/// view reads changed.
struct View<K: 'static, V: 'static, D: Derive<K, V>> {
    store: KeyedStore<K, V>,
    derive: RefCell<D>,
    output: Rc<Value<Option<D::Output>>>,
}

impl<K: Clone + Eq + Hash + 'static, V: 'static, D: Derive<K, V>> View<K, V, D> {
    fn rebuild(&self) -> bool {
        let Some(inner) = self.store.inner.try_value() else {
            return false;
        };
        let output = inner.keys.with_untracked(|keys| {
            let entries = inner.entries.borrow();
            self.derive.borrow_mut().rebuild(keys, &|key, read| {
                if let Some(entry) = entries.get(key) {
                    entry.with_untracked(|value| read(value));
                }
            })
        });
        let mut held = self.output.value.borrow_mut();
        let changed = held.as_ref() != Some(&output);
        *held = Some(output);
        changed
    }
}

impl<K: 'static, V: 'static, D: Derive<K, V>> View<K, V, D> {
    fn computation(&self) -> Option<Rc<Computation>> {
        self.output.source.producer.borrow().upgrade()
    }
}

impl<K: 'static, V: 'static, D: Derive<K, V>> Notify<K, V> for View<K, V, D> {
    fn changed(&self, change: &Change<'_, K, V>) {
        let Some(computation) = self.computation() else {
            return;
        };
        if computation.is_dirty() || computation.is_disposed() {
            return;
        }
        let changed = {
            let _context = Context::enter(Rc::downgrade(&computation), Weak::new());
            let _body = leave_component_body();
            let mut output = self.output.value.borrow_mut();
            let output = output.as_mut().expect("a clean view was built");
            self.derive.borrow_mut().apply(change, output)
        };
        if changed {
            self.output.source.changed();
        }
    }

    fn outdate(&self) {
        if let Some(computation) = self.computation() {
            computation.invalidate(State::Dirty);
        }
    }
}

impl<K: Clone + Eq + Hash + 'static, V: Clone + PartialEq + 'static> KeyedStore<K, V> {
    pub fn sum_by<T>(&self, f: impl Fn(&K, &V) -> T + 'static) -> Memo<T>
    where
        T: Clone + Default + PartialEq + Add<Output = T> + Sub<Output = T> + 'static,
    {
        self.derive(Sum {
            f,
            total: T::default(),
        })
    }

    pub fn max_by<T: Ord + Clone + 'static>(
        &self,
        f: impl Fn(&K, &V) -> T + 'static,
    ) -> Memo<Option<T>> {
        self.derive(Extreme {
            f,
            counts: BTreeMap::new(),
            max: true,
        })
    }

    pub fn min_by<T: Ord + Clone + 'static>(
        &self,
        f: impl Fn(&K, &V) -> T + 'static,
    ) -> Memo<Option<T>> {
        self.derive(Extreme {
            f,
            counts: BTreeMap::new(),
            max: false,
        })
    }

    pub fn sorted_by_key<S: Ord + Clone + 'static>(
        &self,
        f: impl Fn(&K, &V) -> S + 'static,
    ) -> Memo<Vec<SortedItem<K, S>>> {
        self.derive(Sorted {
            f,
            items: HashMap::default(),
            next: 0,
        })
    }

    pub fn filter(&self, f: impl Fn(&K, &V) -> bool + 'static) -> Memo<Vec<K>> {
        self.derive(Filter {
            f,
            items: HashMap::default(),
            kept: Vec::new(),
            next: 0,
        })
    }

    fn derive<D: Derive<K, V>>(&self, derive: D) -> Memo<D::Output> {
        let output = Rc::new(Value::new(None));
        let view = Rc::new(View {
            store: *self,
            derive: RefCell::new(derive),
            output: output.clone(),
        });
        let rebuild = view.clone();
        let tracked: Rc<dyn Tracked> = output.clone();
        let computation = Computation::new(Some(tracked), move || rebuild.rebuild());
        output.source.producer.replace(Rc::downgrade(&computation));
        let id = self.inner.with(|inner| {
            let id = inner.next_view.get();
            inner.next_view.set(id + 1);
            inner.views.borrow_mut().push((id, view));
            id
        });
        let store = *self;
        on_cleanup(move || {
            store.inner.try_with(|inner| {
                inner.views.borrow_mut().retain(|(held, _)| *held != id);
            });
        });
        computation.refresh();
        Memo::from_key(arena::insert_owned_tracked(output))
    }

    #[cfg(test)]
    pub(crate) fn views(&self) -> usize {
        self.inner.with(|inner| inner.views.borrow().len())
    }
}

struct Sum<F, T> {
    f: F,
    total: T,
}

impl<K, V, F, T> Derive<K, V> for Sum<F, T>
where
    F: Fn(&K, &V) -> T + 'static,
    T: Clone + Default + PartialEq + Add<Output = T> + Sub<Output = T> + 'static,
{
    type Output = T;

    fn rebuild(&mut self, keys: &[K], read: Read<'_, K, V>) -> T {
        let f = &self.f;
        let mut total = T::default();
        for key in keys {
            read(key, &mut |value| {
                total = std::mem::take(&mut total) + f(key, value)
            });
        }
        self.total = total.clone();
        total
    }

    fn apply(&mut self, change: &Change<'_, K, V>, output: &mut T) -> bool {
        let f = &self.f;
        let total = std::mem::take(&mut self.total);
        self.total = match change {
            Change::Inserted(key, value) => total + f(key, value),
            Change::Updated(key, old, new) => {
                let (old, new) = (f(key, old), f(key, new));
                if old == new { total } else { total - old + new }
            }
            Change::Removed(key, old) => total - f(key, old),
            Change::Reordered(_) => total,
        };
        put(output, self.total.clone())
    }
}

struct Extreme<F, T> {
    f: F,
    counts: BTreeMap<T, usize>,
    max: bool,
}

impl<F, T: Ord + Clone> Extreme<F, T> {
    fn add(&mut self, value: T) {
        *self.counts.entry(value).or_insert(0) += 1;
    }

    fn take(&mut self, value: &T) {
        if let Some(count) = self.counts.get_mut(value) {
            *count -= 1;
            if *count == 0 {
                self.counts.remove(value);
            }
        }
    }

    fn current(&self) -> Option<T> {
        let found = match self.max {
            true => self.counts.last_key_value(),
            false => self.counts.first_key_value(),
        };
        found.map(|(value, _)| value.clone())
    }
}

impl<K, V, F, T> Derive<K, V> for Extreme<F, T>
where
    F: Fn(&K, &V) -> T + 'static,
    T: Ord + Clone + 'static,
{
    type Output = Option<T>;

    fn rebuild(&mut self, keys: &[K], read: Read<'_, K, V>) -> Option<T> {
        self.counts.clear();
        for key in keys {
            read(key, &mut |value| {
                let value = (self.f)(key, value);
                self.add(value);
            });
        }
        self.current()
    }

    fn apply(&mut self, change: &Change<'_, K, V>, output: &mut Option<T>) -> bool {
        match change {
            Change::Inserted(key, value) => {
                let value = (self.f)(key, value);
                self.add(value);
            }
            Change::Updated(key, old, new) => {
                let (old, new) = ((self.f)(key, old), (self.f)(key, new));
                if old == new {
                    return false;
                }
                self.take(&old);
                self.add(new);
            }
            Change::Removed(key, old) => {
                let old = (self.f)(key, old);
                self.take(&old);
            }
            Change::Reordered(_) => return false,
        }
        put(output, self.current())
    }
}

fn put<T: PartialEq>(output: &mut T, value: T) -> bool {
    let changed = *output != value;
    *output = value;
    changed
}

/// An item of `KeyedStore::sorted_by_key`, with the value that places it.
#[derive(Clone, Debug, PartialEq)]
pub struct SortedItem<K, S> {
    pub key: K,
    pub sort: S,
}

struct Sorted<K, F, S> {
    f: F,
    /// The value that places each key, and a number that orders the keys as the store does.
    items: HashMap<K, (S, u64)>,
    next: u64,
}

impl<K: Clone + Eq + Hash, F, S: Ord + Clone> Sorted<K, F, S> {
    fn arrange(&self, keys: &[K]) -> Vec<SortedItem<K, S>> {
        let mut arranged: Vec<SortedItem<K, S>> = keys
            .iter()
            .filter_map(|key| {
                let (sort, _) = self.items.get(key)?;
                Some(SortedItem {
                    key: key.clone(),
                    sort: sort.clone(),
                })
            })
            .collect();
        // Stable, so ties stay as the store has them.
        arranged.sort_by(|a, b| a.sort.cmp(&b.sort));
        arranged
    }

    /// Where an item placed by `sort`, and numbered `seq`, is or goes among `items`.
    fn position(&self, items: &[SortedItem<K, S>], sort: &S, seq: u64) -> Result<usize, usize> {
        items.binary_search_by(|held| {
            let number = || self.items.get(&held.key).map_or(0, |(_, number)| *number);
            held.sort.cmp(sort).then_with(|| number().cmp(&seq))
        })
    }
}

impl<K, V, F, S> Derive<K, V> for Sorted<K, F, S>
where
    K: Clone + Eq + Hash + 'static,
    F: Fn(&K, &V) -> S + 'static,
    S: Ord + Clone + 'static,
{
    type Output = Vec<SortedItem<K, S>>;

    fn rebuild(&mut self, keys: &[K], read: Read<'_, K, V>) -> Self::Output {
        self.items.clear();
        self.next = 0;
        for key in keys {
            read(key, &mut |value| {
                let sort = (self.f)(key, value);
                self.items.insert(key.clone(), (sort, self.next));
                self.next += 1;
            });
        }
        self.arrange(keys)
    }

    fn apply(&mut self, change: &Change<'_, K, V>, output: &mut Self::Output) -> bool {
        match change {
            Change::Inserted(key, value) => {
                let sort = (self.f)(key, value);
                let seq = self.next;
                self.next += 1;
                let at = self.position(output, &sort, seq).unwrap_or_else(|at| at);
                self.items.insert((*key).clone(), (sort.clone(), seq));
                let key = (*key).clone();
                output.insert(at, SortedItem { key, sort });
                true
            }
            Change::Updated(key, _, new) => {
                let sort = (self.f)(key, new);
                let Some((held, seq)) = self.items.get(*key).filter(|(held, _)| *held != sort)
                else {
                    return false;
                };
                let seq = *seq;
                let Ok(from) = self.position(output, held, seq) else {
                    return false;
                };
                let to = match sort < *held {
                    true => self.position(&output[..from], &sort, seq),
                    false => {
                        let after = from + 1;
                        let to = self.position(&output[after..], &sort, seq);
                        to.map(|to| to + from).map_err(|to| to + from)
                    }
                }
                .unwrap_or_else(|to| to);
                match from < to {
                    true => output[from..=to].rotate_left(1),
                    false => output[to..=from].rotate_right(1),
                }
                output[to].sort = sort.clone();
                self.items.insert((*key).clone(), (sort, seq));
                true
            }
            Change::Removed(key, _) => {
                let at = self
                    .items
                    .get(*key)
                    .map(|(sort, seq)| self.position(output, sort, *seq));
                self.items.remove(*key);
                match at {
                    Some(Ok(at)) => {
                        output.remove(at);
                        true
                    }
                    _ => false,
                }
            }
            Change::Reordered(keys) => {
                for (seq, key) in keys.iter().enumerate() {
                    if let Some(held) = self.items.get_mut(key) {
                        held.1 = seq as u64;
                    }
                }
                self.next = keys.len() as u64;
                let arranged = self.arrange(keys);
                put(output, arranged)
            }
        }
    }
}

struct Filter<K, F> {
    f: F,
    items: HashMap<K, (bool, u64)>,
    kept: Vec<u64>,
    next: u64,
}

impl<K: Clone + Eq + Hash, F> Filter<K, F> {
    fn arrange(&mut self, keys: &[K]) -> Vec<K> {
        self.kept.clear();
        keys.iter()
            .filter(|key| {
                let Some((passes, seq)) = self.items.get(*key) else {
                    return false;
                };
                if *passes {
                    self.kept.push(*seq);
                }
                *passes
            })
            .cloned()
            .collect()
    }
}

impl<K, V, F> Derive<K, V> for Filter<K, F>
where
    K: Clone + Eq + Hash + 'static,
    F: Fn(&K, &V) -> bool + 'static,
{
    type Output = Vec<K>;

    fn rebuild(&mut self, keys: &[K], read: Read<'_, K, V>) -> Vec<K> {
        self.items.clear();
        self.next = 0;
        for key in keys {
            read(key, &mut |value| {
                let passes = (self.f)(key, value);
                self.items.insert(key.clone(), (passes, self.next));
                self.next += 1;
            });
        }
        self.arrange(keys)
    }

    fn apply(&mut self, change: &Change<'_, K, V>, output: &mut Vec<K>) -> bool {
        match change {
            Change::Inserted(key, value) => {
                let passes = (self.f)(key, value);
                let seq = self.next;
                self.next += 1;
                self.items.insert((*key).clone(), (passes, seq));
                if passes {
                    self.kept.push(seq);
                    output.push((*key).clone());
                }
                passes
            }
            Change::Updated(key, _, new) => {
                let passes = (self.f)(key, new);
                let Some((held, seq)) = self.items.get_mut(*key) else {
                    return false;
                };
                if *held == passes {
                    return false;
                }
                *held = passes;
                match (self.kept.binary_search(seq), passes) {
                    (Err(at), true) => {
                        self.kept.insert(at, *seq);
                        output.insert(at, (*key).clone());
                    }
                    (Ok(at), false) => {
                        self.kept.remove(at);
                        output.remove(at);
                    }
                    _ => return false,
                }
                true
            }
            Change::Removed(key, _) => {
                let Some((true, seq)) = self.items.remove(*key) else {
                    return false;
                };
                let Ok(at) = self.kept.binary_search(&seq) else {
                    return false;
                };
                self.kept.remove(at);
                output.remove(at);
                true
            }
            Change::Reordered(keys) => {
                for (seq, key) in keys.iter().enumerate() {
                    if let Some(held) = self.items.get_mut(key) {
                        held.1 = seq as u64;
                    }
                }
                self.next = keys.len() as u64;
                let arranged = self.arrange(keys);
                put(output, arranged)
            }
        }
    }
}
