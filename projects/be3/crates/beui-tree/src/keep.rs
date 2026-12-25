//! `KeepAlive`: subtrees built once and kept, paused, while nothing shows them, for any tree.
//! Each tree writes its `Kept` over [`kept`], giving it a way to show a child it does not own.

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};

use crate::children::Unwrapped;
use crate::reactive::{Build, component};
use be_lib_stable_hash::{HashMap, HashSet};
use beui_reactive::{
    Scope, ScopeContext, Set, Signal, create_effect, create_memo, create_signal, current_scope,
    on_cleanup, provide_context, untrack, use_context,
};

use std::hash::{BuildHasher, Hash, Hasher};
use std::rc::Rc;

use crate::component::MissingProp;
use crate::prop::Prop;
use beui_reactive::{Get, Memo};

/// A key with its type forgotten, so one `KeepAlive` keeps keys of any type.
#[derive(Clone)]
pub struct AnyKey {
    value: Rc<dyn Any>,
    hash: u64,
    equals: fn(&dyn Any, &dyn Any) -> bool,
}

impl AnyKey {
    /// Forgets `key`'s type. A key that already is an `AnyKey` is kept as it is, so erasing
    /// twice still finds the same entry.
    pub fn new<K: Hash + Eq + 'static>(key: K) -> Self {
        if let Some(key) = (&key as &dyn Any).downcast_ref::<AnyKey>() {
            return key.clone();
        }
        let mut hasher = be_lib_stable_hash::State::default().build_hasher();
        TypeId::of::<K>().hash(&mut hasher);
        key.hash(&mut hasher);
        Self {
            value: Rc::new(key),
            hash: hasher.finish(),
            equals: |a, b| match (a.downcast_ref::<K>(), b.downcast_ref::<K>()) {
                (Some(a), Some(b)) => a == b,
                _ => false,
            },
        }
    }
}

impl PartialEq for AnyKey {
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash && (self.equals)(&*self.value, &*other.value)
    }
}

impl Eq for AnyKey {}

impl Hash for AnyKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.hash.hash(state);
    }
}

/// What a `Kept` is known by in its `KeepAlive`: its `key`, or, without one, nothing, so a
/// `KeepAlive` keeps one unkeyed subtree.
pub trait KeptKey: 'static {
    fn into_any_key(self) -> AnyKey;
}

impl KeptKey for MissingProp {
    fn into_any_key(self) -> AnyKey {
        AnyKey::new(())
    }
}

impl<K: Hash + Eq + 'static> KeptKey for K {
    fn into_any_key(self) -> AnyKey {
        AnyKey::new(self)
    }
}

/// Which keys a `KeepAlive` keeps while nothing shows them: all of them, or the keys a list
/// names (`keep={open_tabs}`), a `Prop` or a `Memo`, read as it changes, so a key dropped from
/// it goes for good.
pub trait KeepSet: 'static {
    /// The keys kept, read tracked, or `None` when every key is.
    fn keys(&self) -> Option<Vec<AnyKey>>;
}

impl KeepSet for MissingProp {
    fn keys(&self) -> Option<Vec<AnyKey>> {
        None
    }
}

impl<K: Hash + Eq + Clone + 'static> KeepSet for Prop<Vec<K>> {
    fn keys(&self) -> Option<Vec<AnyKey>> {
        Some(self.with(|keys| keys.iter().cloned().map(AnyKey::new).collect()))
    }
}

// A bare generic prop takes the value as written, so a memo arrives as a `Memo`, not a `Prop`.
impl<K: Hash + Eq + Clone + 'static> KeepSet for Memo<Vec<K>> {
    fn keys(&self) -> Option<Vec<AnyKey>> {
        Some(self.with(|keys: &Vec<K>| keys.iter().cloned().map(AnyKey::new).collect()))
    }
}

/// Whether the kept subtree around the caller (a `Kept`) is shown, and every
/// kept subtree around that: `None` outside any. What a kept subtree holds outside itself while
/// hidden (a dock it joined) lets go by it, and takes back when it shows again.
pub fn kept_shown() -> Option<Memo<bool>> {
    beui_reactive::use_context::<KeptShown>().map(|KeptShown(shown)| shown)
}

/// What a `Kept` provides its subtree for `kept_shown()`.
#[doc(hidden)]
pub fn provide_kept_shown(shown: Memo<bool>) {
    beui_reactive::provide_context(KeptShown(shown));
}

#[derive(Clone, Copy)]
struct KeptShown(Memo<bool>);

struct Entry {
    /// The kept child, of whatever type its tree's children are.
    node: Rc<dyn Any>,
    scope: Rc<Scope>,
    /// The `Kept` that shows it now, if any.
    borrower: Signal<Option<u64>>,
    /// Whether what the borrower sits in is shown.
    around: Signal<Option<Memo<bool>>>,
}

/// Where a `KeepAlive` holds an entry: its key, and the type of child it keeps, so that a
/// nested tree's `Kept` sharing a key with another tree's finds its own entry, not theirs.
type Slot = (TypeId, AnyKey);

struct Cache {
    owner: Option<ScopeContext>,
    entries: RefCell<HashMap<Slot, Entry>>,
    next: Cell<u64>,
    /// The keys kept while nothing shows them, or `None` when every key is.
    keeps: Option<Memo<HashSet<AnyKey>>>,
    /// The keys whose subtree keeps running, and counts as shown, while nothing shows it.
    awake: Option<Memo<HashSet<AnyKey>>>,
}

impl Cache {
    fn kept(&self, key: &AnyKey) -> bool {
        self.keeps
            .is_none_or(|keeps| keeps.with_untracked(|keeps| keeps.contains(key)))
    }

    fn awake(&self, key: &AnyKey) -> bool {
        self.awake
            .is_some_and(|awake| awake.with_untracked(|awake| awake.contains(key)))
    }

    /// Pauses every entry nothing shows, or resumes it while its key is awake.
    fn wake(&self) {
        let hidden: Vec<(Rc<Scope>, bool)> = self
            .entries
            .borrow()
            .iter()
            .filter(|(_, entry)| entry.borrower.get_untracked().is_none())
            .map(|((_, key), entry)| (entry.scope.clone(), self.awake(key)))
            .collect();
        for (scope, awake) in hidden {
            match awake {
                true => scope.resume(),
                false => scope.pause(),
            }
        }
    }

    /// Forgets every entry its keep set dropped that nothing shows.
    fn trim(&self) {
        let dropped: Vec<Entry> = {
            let mut entries = self.entries.borrow_mut();
            let gone: Vec<Slot> = entries
                .iter()
                .filter(|((_, key), entry)| {
                    entry.borrower.get_untracked().is_none() && !self.kept(key)
                })
                .map(|(slot, _)| slot.clone())
                .collect();
            gone.iter()
                .filter_map(|slot| entries.remove(slot))
                .collect()
        };
        for entry in dropped {
            entry.scope.dispose();
        }
    }
}

#[derive(Clone)]
struct KeepAliveCache(Rc<Cache>);

/// The `KeepAlive` around where it is read (`keep_alive`), for a `Kept` built outside its
/// subtree (`kept_within`): a place that shows what the `KeepAlive` keeps without lying inside
/// it, as a dock's bar shown by the host the dock lends its bars to.
#[derive(Clone)]
pub struct KeepAliveHandle(Rc<Cache>);

/// The `KeepAlive` around the current scope, if any.
pub fn keep_alive() -> Option<KeepAliveHandle> {
    use_context::<KeepAliveCache>().map(|KeepAliveCache(cache)| KeepAliveHandle(cache))
}

/// Keeps the subtrees the `Kept`s inside it build, by key, while nothing shows them: a
/// subtree is built the first time a `Kept` with its key is, paused (nothing in it runs)
/// while no `Kept` shows it, and resumed and shown again by the next `Kept` with that key,
/// wherever it is. Given `keep`, a key it no longer lists is dropped once nothing shows it.
/// Two `Kept`s with one key shown at once show it where the one built last is. A key `awake`
/// lists keeps running while hidden, and counts as shown: what it serves is shown elsewhere (a
/// dock tab whose own dock joined the one around it).
///
/// A kept subtree belongs to the `KeepAlive` and goes when it does. While a `Kept` shows it, it
/// reads the context provided around that `Kept` (an overlay's presence, say); hidden, the
/// context around the `KeepAlive`.
#[component]
pub fn KeepAlive<B, KS, AS>(keep: KS, awake: AS, #[prop(children)] content: Build<B>) -> B::Output
where
    B: Unwrapped + 'static,
    KS: KeepSet,
    AS: KeepSet,
{
    let cache = Rc::new(Cache {
        owner: current_scope(),
        entries: RefCell::default(),
        next: Cell::new(0),
        keeps: untrack(|| keep.keys().is_some())
            .then(|| create_memo(move || keep.keys().unwrap_or_default().into_iter().collect())),
        // Left out, `awake` lists nothing.
        awake: untrack(|| awake.keys().is_some())
            .then(|| create_memo(move || awake.keys().unwrap_or_default().into_iter().collect())),
    });
    if let Some(awake) = cache.awake {
        let watched = cache.clone();
        create_effect(move || {
            awake.with(|_| ());
            untrack(|| watched.wake());
        });
    }
    if let Some(keeps) = cache.keeps {
        let watched = cache.clone();
        create_effect(move || {
            keeps.with(|_| ());
            untrack(|| watched.trim());
        });
    }
    let held = cache.clone();
    on_cleanup(move || {
        let entries: Vec<Entry> = held
            .entries
            .borrow_mut()
            .drain()
            .map(|(_, entry)| entry)
            .collect();
        for entry in entries {
            // A `Kept` outside this `KeepAlive` (`kept_within`) lets go of what it shows.
            entry.borrower.set(None);
            entry.scope.dispose();
        }
    });
    provide_context(KeepAliveCache(cache));
    content.call().unwrapped()
}

/// The body of a tree's `Kept`: the subtree its `KeepAlive` keeps by `key` (without one, the
/// one unkeyed subtree of that `KeepAlive`), built from `content` the first time, shown here
/// by `lend`, and kept, paused, after this `Kept` goes, until another `Kept` with that key
/// shows it again. `lend` is the tree's one part: a child of its own that shows a child it
/// does not own while the prop holds it (a portal), which a takeover moves from one `Kept` to
/// another without the child ever sitting in two slots. Inside the subtree, `kept_shown()`
/// says whether it is shown, so what it holds outside itself (a dock it joined) lets go while
/// it is hidden. It reads the context around the `Kept` showing it: what it reads while it
/// builds comes from the `Kept` that first built it. A `Kept` inside another one's subtree
/// pauses with it.
pub fn kept<C: Clone + 'static>(
    key: AnyKey,
    content: Build<C>,
    lend: impl FnOnce(Prop<Option<C>>) -> C,
) -> C {
    let within = keep_alive().expect("a `Kept` is built inside a `KeepAlive`");
    kept_within(within, key, content, lend)
}

/// `kept`, of the `KeepAlive` `within` names rather than the one around it: the subtree it
/// keeps by `key` shown here, though here lies outside that `KeepAlive`.
pub fn kept_within<C: Clone + 'static>(
    within: KeepAliveHandle,
    key: AnyKey,
    content: Build<C>,
    lend: impl FnOnce(Prop<Option<C>>) -> C,
) -> C {
    let KeepAliveHandle(cache) = within;
    let me = cache.next.get();
    cache.next.set(me + 1);
    let around = kept_shown();
    // The kept subtree reads the context of the place that shows it.
    let here = current_scope();
    let slot: Slot = (TypeId::of::<C>(), key.clone());
    let found = cache.entries.borrow().get(&slot).map(|entry| {
        (
            entry
                .node
                .downcast_ref::<C>()
                .expect("an entry's slot names the type of child it keeps")
                .clone(),
            entry.scope.clone(),
            entry.borrower,
            entry.around,
        )
    });
    let node = match found {
        Some((node, scope, borrower, held_around)) => {
            borrower.set(Some(me));
            held_around.set(around);
            scope.read_context_from(here.as_ref());
            scope.resume();
            node
        }
        None => {
            let scope = Rc::new(
                cache
                    .owner
                    .as_ref()
                    .and_then(ScopeContext::child)
                    .unwrap_or_else(Scope::detached)
                    .pausable(),
            );
            let borrower = create_signal_in(&scope, Some(me));
            let held_around = create_signal_in(&scope, around);
            scope.read_context_from(here.as_ref());
            let node = scope.context().run(|| {
                let awake = cache.awake;
                let named = key.clone();
                let shown = create_memo(move || {
                    let woken =
                        awake.is_some_and(|awake| awake.with(|awake| awake.contains(&named)));
                    (borrower.get().is_some() || woken)
                        && held_around.get().is_none_or(|around| around.get())
                });
                provide_kept_shown(shown);
                content.call()
            });
            cache.entries.borrow_mut().insert(
                slot.clone(),
                Entry {
                    node: Rc::new(node.clone()),
                    scope,
                    borrower,
                    around: held_around,
                },
            );
            node
        }
    };
    // Hidden with the subtree around it (a `Kept` of another `KeepAlive`), and shown with it.
    if let Some(around) = around {
        let followed = cache.clone();
        let slot = slot.clone();
        create_effect(move || {
            let shown = around.get();
            let entries = followed.entries.borrow();
            let Some(entry) = entries
                .get(&slot)
                .filter(|entry| entry.borrower.get_untracked() == Some(me))
            else {
                return;
            };
            let scope = entry.scope.clone();
            drop(entries);
            match shown {
                true => scope.resume(),
                false => scope.pause(),
            }
        });
    }
    let lender = cache.clone();
    let lent = slot.clone();
    let released = cache;
    on_cleanup(move || {
        let entries = released.entries.borrow();
        let Some(entry) = entries.get(&slot) else {
            return;
        };
        if entry.borrower.get_untracked() != Some(me) {
            return;
        }
        entry.borrower.set(None);
        entry.around.set(None);
        // Hidden, it reads the context around its `KeepAlive` again, not a place that is gone.
        entry.scope.read_context_from(None);
        let keep = released.kept(&key);
        let scope = entry.scope.clone();
        drop(entries);
        match keep {
            true if released.awake(&key) => {}
            true => scope.pause(),
            false => {
                // Taken out before it is disposed: a `Kept` in it releases into these entries.
                let removed = released.entries.borrow_mut().remove(&slot);
                if let Some(entry) = removed {
                    entry.scope.dispose();
                }
            }
        }
    });
    lend(Prop::dynamic(move || {
        // Its entry goes before this does when the `KeepAlive` does (`kept_within`).
        let borrower = lender.entries.borrow().get(&lent)?.borrower;
        (borrower.get() == Some(me)).then(|| node.clone())
    }))
}

/// A signal owned by `scope`, so it goes with the kept subtree rather than with the `Kept`
/// that first built it.
fn create_signal_in<T: 'static>(scope: &Rc<Scope>, value: T) -> Signal<T> {
    scope.context().run(|| create_signal(value))
}
