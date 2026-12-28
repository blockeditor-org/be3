use crate::components::virtual_list::VirtualListProps;
use crate::reactive::Callback;
use crate::reactive::ForEachFill;
use crate::reactive::Get;
use crate::reactive::HandedOn;
use crate::reactive::OwnedSignal;
use crate::reactive::Scope;
use crate::reactive::Set;
use crate::reactive::ShownRow;
use crate::reactive::Trigger;
use crate::reactive::create_effect;
use crate::reactive::create_trigger;
use crate::reactive::on_cleanup;
use crate::reactive::owner_scope;
use crate::reactive::untrack;
use crate::selection::RowKey;
use crate::selection::RowWatcher;
use crate::selection::SelectableRows;
use crate::selection::register_rows;
use crate::selection::unregister_rows;
use beui_core::current::with_document;
use beui_reactive::{KeyOrder, Numbered};
use beui_types::NodeId;
use std::cell::Cell;
use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;
use std::rc::Weak;

struct Slot<K: 'static> {
    /// Dropped before what is built in it reads.
    scope: Scope,
    node: NodeId,
    key: OwnedSignal<K>,
    /// Which of its key's rows this is, for a key shown more than once.
    repeat: usize,
    index: OwnedSignal<usize>,
    handed: HandedOn,
}

type Held<K> = Rc<RefCell<Option<Slot<K>>>>;

struct Pool<K: 'static> {
    free: Vec<Slot<K>>,
    shown: Vec<Held<K>>,
    live: usize,
    peak: usize,
}

pub(crate) fn virtual_list<K>(props: VirtualListProps<K>) -> NodeId
where
    K: Clone + Hash + Eq + 'static,
{
    let VirtualListProps {
        value: keys,
        item_size,
        direction,
        overscan,
        anchor,
        text,
        handle,
        item,
    } = props;
    let pool = Rc::new(RefCell::new(Pool::<K> {
        free: Vec::new(),
        shown: Vec::new(),
        live: 0,
        peak: 0,
    }));
    let order = Rc::new(RefCell::new(KeyOrder::default()));
    let rows = Rc::new(Rows {
        list: Cell::new(None),
        order: Rc::clone(&order),
        pool: Rc::clone(&pool),
        text,
        watchers: RefCell::new(Vec::new()),
        fill: handle.map(|handle| handle.claim()),
        built: create_trigger(),
    });
    let owner = owner_scope();
    let building = Rc::clone(&pool);
    let announcing = Rc::clone(&rows);
    let list = with_document(|document| {
        document.create_virtual_list(order, move |numbered: Numbered<K>| {
            let index = announcing.place(&numbered).unwrap_or(0);
            let (key, repeat) = numbered;
            let slot = match reusable(&building, &key) {
                Some(mut slot) => {
                    let handed = slot.key.with_untracked(|shown| *shown != key);
                    slot.repeat = repeat;
                    let place = || {
                        slot.key.set(key);
                        slot.index.set(index);
                    };
                    let show = || {
                        slot.scope.resume();
                        slot.scope.flush_owned();
                    };
                    if handed {
                        with_document(|document| document.hand_on_row(slot.node));
                        slot.handed.hand_on(place, show);
                    } else {
                        place();
                        show();
                    }
                    slot
                }
                None => {
                    let scope = owner
                        .as_ref()
                        .and_then(|owner| owner.child())
                        .unwrap_or_else(Scope::detached)
                        .pausable();
                    let signal = OwnedSignal::new(key);
                    let place = OwnedSignal::new(index);
                    let handed = (signal.read_only(), place.read_only());
                    let (node, handed) = scope.run(|| {
                        let row = HandedOn::provide();
                        (item.call(handed), row)
                    });
                    scope.flush_owned();
                    Slot {
                        node,
                        key: signal,
                        repeat,
                        index: place,
                        handed,
                        scope,
                    }
                }
            };
            let node = slot.node;
            let shown_key = slot.key.with_untracked(Clone::clone);
            let shown: Held<K> = Rc::new(RefCell::new(Some(slot)));
            {
                let mut held = building.borrow_mut();
                held.live += 1;
                held.peak = held.peak.max(held.live);
                held.shown.push(Rc::clone(&shown));
            }
            let releasing = Rc::clone(&building);
            let leaving = Rc::clone(&announcing);
            on_cleanup(move || {
                {
                    let mut held = releasing.borrow_mut();
                    held.shown.retain(|other| !Rc::ptr_eq(other, &shown));
                    let Some(slot) = shown.borrow_mut().take() else {
                        return;
                    };
                    held.live -= 1;
                    // What a row still does for a key that is gone, such as being dragged, ends.
                    let gone = slot
                        .key
                        .with_untracked(|key| leaving.place(&(key.clone(), slot.repeat)).is_none());
                    if !gone && held.free.len() < held.peak {
                        slot.scope.pause();
                        held.free.push(slot);
                    }
                }
                leaving.built.notify();
            });
            announcing.announce(node, shown_key);
            announcing.built.notify();
            node
        })
    });
    rows.list.set(Some(list.id()));
    register_rows(list.id(), Rc::clone(&rows) as Rc<dyn SelectableRows>);
    let listed = list.id();
    on_cleanup(move || unregister_rows(listed));
    on_cleanup(move || {
        let (free, shown) = {
            let mut held = pool.borrow_mut();
            (
                std::mem::take(&mut held.free),
                std::mem::take(&mut held.shown),
            )
        };
        drop(free);
        for slot in shown {
            drop(slot.borrow_mut().take());
        }
    });
    create_effect(move || {
        let direction = direction.get();
        with_document(|document| document.set_virtual_list_direction::<K>(list, direction))
    });
    if rows.fill.is_some() {
        let rows = Rc::clone(&rows);
        create_effect(move || {
            rows.built.track();
            untrack(|| rows.report());
        });
    }
    create_effect(move || {
        let keys = keys.get();
        if rows.order.borrow().holds(&keys) {
            return;
        }
        let previous = rows.told_keys();
        with_document(|document| document.set_virtual_list_keys(list, &keys));
        if let Some(fill) = rows.fill {
            fill.keys(Rc::from(keys));
        }
        untrack(|| {
            rows.place_shown();
            rows.built.notify();
            rows.keys_changed(&previous);
        });
    });
    create_effect(move || {
        let overscan = overscan.get();
        with_document(|document| document.set_virtual_list_overscan::<K>(list, overscan))
    });
    create_effect(move || {
        let anchor = anchor.get();
        with_document(|document| document.set_virtual_list_anchor::<K>(list, anchor))
    });
    create_effect(move || {
        let item_size = item_size.get();
        with_document(|document| document.set_virtual_list_item_size::<K>(list, item_size))
    });
    list.id()
}

fn reusable<K: Eq>(pool: &Rc<RefCell<Pool<K>>>, key: &K) -> Option<Slot<K>> {
    {
        let mut held = pool.borrow_mut();
        if let Some(at) = held
            .free
            .iter()
            .rposition(|slot| slot.key.with_untracked(|shown| shown == key))
        {
            return Some(held.free.swap_remove(at));
        }
    }
    let slot = pool.borrow_mut().free.pop()?;
    debug_assert!(
        !with_document(|document| document.row_in_use(slot.node)),
        "a list lets go of no row in use"
    );
    Some(slot)
}

struct Rows<K: 'static> {
    list: Cell<Option<NodeId>>,
    /// The document's list sets it.
    order: Rc<RefCell<KeyOrder<K>>>,
    pool: Rc<RefCell<Pool<K>>>,
    text: Callback<K, String>,
    watchers: RefCell<Vec<Weak<dyn RowWatcher>>>,
    /// The handle this list fills, if given one.
    fill: Option<ForEachFill<K, NodeId>>,
    /// Notified when a row is built or let go, or the keys change, so the handle hears of
    /// the rows once per flush however many changed.
    built: Trigger,
}

impl<K: Clone + Hash + Eq + 'static> Rows<K> {
    fn watchers(&self) -> Vec<Rc<dyn RowWatcher>> {
        let mut watchers = self.watchers.borrow_mut();
        watchers.retain(|watcher| watcher.strong_count() > 0);
        watchers.iter().filter_map(Weak::upgrade).collect()
    }

    /// The keys as its watchers are told them, none if nothing watches.
    fn told_keys(&self) -> Vec<RowKey> {
        if self.watchers().is_empty() {
            return Vec::new();
        }
        let order = self.order.borrow();
        let keys = order.keys().iter();
        keys.map(|(key, _)| RowKey::new(key.clone())).collect()
    }

    fn keys_changed(&self, previous: &[RowKey]) {
        let Some(list) = self.list.get() else {
            return;
        };
        for watcher in self.watchers() {
            watcher.keys_changed(list, previous);
        }
    }

    /// Hands each built row its place in the new order.
    fn place_shown(&self) {
        let shown: Vec<Held<K>> = self.pool.borrow().shown.clone();
        for held in shown {
            let held = held.borrow();
            let Some(slot) = held.as_ref() else {
                continue;
            };
            let key = slot.key.with_untracked(Clone::clone);
            if let Some(index) = self.place(&(key, slot.repeat))
                && slot.index.get_untracked() != index
            {
                slot.index.set(index);
            }
        }
    }

    /// Tells the handle, if any, the rows built, in the order shown.
    fn report(&self) {
        let Some(fill) = self.fill else {
            return;
        };
        let mut rows: Vec<ShownRow<K, NodeId>> = self
            .pool
            .borrow()
            .shown
            .iter()
            .filter_map(|held| {
                let held = held.borrow();
                let slot = held.as_ref()?;
                Some(ShownRow {
                    key: slot.key.with_untracked(Clone::clone),
                    index: slot.index.read_only(),
                    nodes: vec![slot.node],
                })
            })
            .collect();
        rows.sort_by_key(|row| row.index.get_untracked());
        fill.rows(rows);
    }

    fn announce(&self, node: NodeId, key: K) {
        let Some(list) = self.list.get() else {
            return;
        };
        for watcher in self.watchers() {
            watcher.row_shown(list, node, RowKey::new(key.clone()));
        }
    }

    fn place(&self, key: &Numbered<K>) -> Option<usize> {
        self.order.borrow().place(key)
    }
}

impl<K: Clone + Hash + Eq + 'static> SelectableRows for Rows<K> {
    fn count(&self) -> usize {
        self.order.borrow().keys().len()
    }

    fn key_at(&self, index: usize) -> Option<RowKey> {
        let order = self.order.borrow();
        let (key, _) = order.keys().get(index)?;
        Some(RowKey::new(key.clone()))
    }

    fn index_of(&self, key: &RowKey) -> Option<usize> {
        self.place(&(key.get::<K>()?.clone(), 0))
    }

    fn shown(&self) -> Vec<(RowKey, NodeId)> {
        self.pool
            .borrow()
            .shown
            .iter()
            .filter_map(|held| {
                let held = held.borrow();
                let slot = held.as_ref()?;
                Some((
                    RowKey::new(slot.key.with_untracked(Clone::clone)),
                    slot.node,
                ))
            })
            .collect()
    }

    fn text(&self, key: &RowKey) -> Option<String> {
        let key = key.get::<K>()?.clone();
        (!self.text.is_empty()).then(|| self.text.call(key))
    }

    fn watch(&self, watcher: &Rc<dyn RowWatcher>) {
        let mut watchers = self.watchers.borrow_mut();
        let held = Rc::downgrade(watcher);
        if !watchers.iter().any(|other| Weak::ptr_eq(other, &held)) {
            watchers.push(held);
        }
    }
}
