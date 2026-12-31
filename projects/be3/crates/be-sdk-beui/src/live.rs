use std::cell::RefCell;
use std::rc::Rc;

use be_sdk::{Live, Subscription};
use beui::reactive::*;

/// How beui reads a `Live`.
pub trait LiveExt<T> {
    /// The value now, tracked: what reads it runs again as it changes, and waits (at the nearest
    /// `Loading`, when read outside a memo; a memo that reads it is pending) while it has not
    /// arrived.
    fn get(&self) -> T;

    /// The value as a memo, which follows it for as long as the calling scope lives.
    fn signal(&self) -> Memo<T>
    where
        T: PartialEq;
}

impl<T: 'static> LiveExt<T> for Live<T> {
    fn get(&self) -> T {
        let heard = self.kept(|| Heard::kept(self)).unwrap_or_else(|| {
            let heard = Rc::new(Heard::of(self));
            if tracking() {
                let read = (self.clone(), Rc::clone(&heard));
                on_cleanup(move || drop(read));
            }
            heard
        });
        heard.read(self)
    }

    fn signal(&self) -> Memo<T>
    where
        T: PartialEq,
    {
        let live = self.clone();
        let heard = live
            .kept(|| Heard::kept(&live))
            .unwrap_or_else(|| Rc::new(Heard::of(&live)));
        // A preview that reads it would be kept without what it is about to say.
        if arrival(&live, &live.current()) == Err(Pending::Loading) {
            let (live, changed) = (live.clone(), heard.changed.handle());
            crate::loading::hold_picture_until(move || {
                changed.track();
                arrival(&live, &live.current())
            });
        }
        create_memo(move || heard.read(&live))
    }
}

/// Notified each time `live` changes, one the editor keeps (`Live::kept`).
pub(crate) fn changes<T: 'static>(live: &Live<T>) -> Trigger {
    let heard = live.kept(|| Heard::kept(live));
    heard.expect("one the editor keeps").changed.handle()
}

/// What tells the graph that a `Live` changed.
struct Heard {
    changed: OwnedTrigger,
    /// What a reader waits on, made by the first to find the value not there yet.
    waited: Rc<RefCell<Option<OwnedSource<()>>>>,
    _changes: Subscription,
}

impl Heard {
    /// One the editor keeps, so it does not hold `live`, which holds the editor's state. Its
    /// value is always there.
    fn kept<T: 'static>(live: &Live<T>) -> Self {
        let changed = OwnedTrigger::new();
        let change = changed.handle();
        Self {
            _changes: live.on_change(move || change.notify()),
            changed,
            waited: Rc::default(),
        }
    }

    fn of<T: 'static>(live: &Live<T>) -> Self {
        let changed = OwnedTrigger::new();
        let waited = Rc::<RefCell<Option<OwnedSource<()>>>>::default();
        let (change, waits, read) = (changed.handle(), Rc::clone(&waited), live.clone());
        Self {
            _changes: live.on_change(move || {
                if let Some(waited) = &*waits.borrow() {
                    waited.set(arrival(&read, &read.current()));
                }
                change.notify();
            }),
            changed,
            waited,
        }
    }

    fn read<T: 'static>(&self, live: &Live<T>) -> T {
        self.changed.track();
        let value = live.current();
        if live.pending(&value).is_some() {
            let mut waited = self.waited.borrow_mut();
            let waited = waited.get_or_insert_with(|| arrival(live, &value).into());
            let _waits = waited.get();
        }
        value
    }
}

fn arrival<T: 'static>(live: &Live<T>, value: &T) -> Ready<()> {
    live.pending(value).cloned().map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests;
