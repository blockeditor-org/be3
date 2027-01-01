use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use std::rc::Weak;

use crate::computation::Computation;
use crate::scope::{Cleanup, current_owner};
use crate::signal::Tracked;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Key {
    index: u32,
    generation: u32,
}

struct Slot {
    generation: u32,
    held: Held,
}

enum Held {
    Nothing,
    Value(Rc<dyn Any>),
    Tracked(Rc<dyn Tracked>),
    Computation(Weak<Computation>),
}

struct Arena {
    slots: Vec<Slot>,
    free: Vec<u32>,
}

thread_local! {
    static ARENA: RefCell<Arena> = const {
        RefCell::new(Arena {
            slots: Vec::new(),
            free: Vec::new(),
        })
    };
}

pub(crate) fn insert(value: Rc<dyn Any>) -> Key {
    insert_held(Held::Value(value))
}

pub(crate) fn insert_tracked(value: Rc<dyn Tracked>) -> Key {
    insert_held(Held::Tracked(value))
}

pub(crate) fn insert_owned(value: Rc<dyn Any>) -> Key {
    insert_owned_held(Held::Value(value))
}

pub(crate) fn insert_owned_tracked(value: Rc<dyn Tracked>) -> Key {
    insert_owned_held(Held::Tracked(value))
}

/// A slot naming a computation, freed with the current scope: an `Effect` handle, which needs
/// no allocation of its own.
pub(crate) fn insert_owned_computation(computation: Weak<Computation>) -> Key {
    insert_owned_held(Held::Computation(computation))
}

fn insert_owned_held(held: Held) -> Key {
    let owner = current_owner();
    let key = insert_held(held);
    owner.add(Cleanup::Free(key));
    key
}

fn insert_held(held: Held) -> Key {
    ARENA.with(|arena| {
        let mut arena = arena.borrow_mut();
        match arena.free.pop() {
            Some(index) => {
                let slot = &mut arena.slots[index as usize];
                slot.held = held;
                Key {
                    index,
                    generation: slot.generation,
                }
            }
            None => {
                let index = u32::try_from(arena.slots.len()).expect("too many reactive values");
                arena.slots.push(Slot {
                    generation: 0,
                    held,
                });
                Key {
                    index,
                    generation: 0,
                }
            }
        }
    })
}

/// What `key` holds, as `read` has it: none once it was freed.
fn held<R>(key: Key, read: impl FnOnce(&Held) -> Option<R>) -> Option<R> {
    ARENA.with(|arena| {
        let arena = arena.borrow();
        let slot = arena.slots.get(key.index as usize)?;
        (slot.generation == key.generation).then(|| read(&slot.held))?
    })
}

pub(crate) fn get_computation(key: Key) -> Option<Rc<Computation>> {
    held(key, |held| match held {
        Held::Computation(computation) => computation.upgrade(),
        _ => None,
    })
}

pub(crate) fn get<T: 'static>(key: Key) -> Option<Rc<T>> {
    let value: Rc<dyn Any> = held(key, |held| match held {
        Held::Value(value) => Some(value.clone()),
        Held::Tracked(value) => Some(value.clone()),
        Held::Nothing | Held::Computation(_) => None,
    })?;
    value.downcast().ok()
}

pub(crate) fn remove(key: Key) {
    let removed = ARENA.try_with(|arena| {
        let mut arena = arena.borrow_mut();
        let slot = arena.slots.get_mut(key.index as usize)?;
        if slot.generation != key.generation {
            return None;
        }
        let held = std::mem::replace(&mut slot.held, Held::Nothing);
        slot.generation = slot.generation.wrapping_add(1);
        arena.free.push(key.index);
        Some(held)
    });
    if let Ok(Some(Held::Tracked(tracked))) = &removed {
        tracked.source().freed.set(true);
    }
    drop(removed);
}

/// How many reactive values this thread holds now: a test of a document's whole life compares
/// it before and after, so a value its scopes left alive shows.
pub fn live_values() -> usize {
    ARENA.with(|arena| {
        let arena = arena.borrow();
        arena.slots.len() - arena.free.len()
    })
}

/// Adds to a list of which most hold one or two: `Vec` makes room for four at once.
pub(crate) fn push_to_short<T>(list: &mut Vec<T>, item: T) {
    if list.len() == list.capacity() && list.len() < 4 {
        list.reserve_exact(list.len().max(1));
    }
    list.push(item);
}
