use be_lib_stable_hash::{HashMap, HashSet};
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use be_lib_ready::{Pending, Ready};
use be_sdk_api::BlockQuery;
use be_sdk_api::blocks::BlockSubject;
use uuid::Uuid;

use crate::Search;
use crate::editor::ShownValue;
use crate::state::{Callbacks, ChangeFlags, Subscription};
use crate::toolkit::hooks;

/// What a `Live` tells of: those of one subject are told together.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Subject {
    Block(BlockSubject),
    /// The blocks a query lists and their order: not what is known of each.
    Order(BlockQuery),
    /// The size of one of the blocks a query lists.
    Size(BlockQuery, Uuid),
    /// What is known of a block, whichever query listed it.
    Info(Uuid),
    /// Whether a query of the editor's failed.
    Failing,
    Search(Search),
    Focus,
    Catalog,
    Hosting,
    Peers,
    Watch(TypeId),
    Docks,
    /// An artifact's settings, as edited and as stored.
    Settings,
    SavedSettings,
    /// The size its content wants.
    Intrinsic,
    /// How an editor is shown.
    Shown(ShownValue),
}

/// What the host tells an editor now, which changes: `current` reads it, and `on_change` hears
/// that it did.
///
/// Taking one is what has it fetched. One of a block, a query or a search is followed until its
/// last holder drops it, and any other for the editor's life.
pub struct Live<T> {
    told: Rc<Told>,
    subject: Subject,
    read: Rc<dyn Fn() -> T>,
    pending: Option<fn(&T) -> Option<&Pending>>,
    held: Option<Rc<Subscription>>,
}

impl<T> Clone for Live<T> {
    fn clone(&self) -> Self {
        Self {
            told: Rc::clone(&self.told),
            subject: self.subject.clone(),
            read: Rc::clone(&self.read),
            pending: self.pending,
            held: self.held.clone(),
        }
    }
}

impl<T: 'static> Live<T> {
    /// `read` is kept for as long as a callback of it is, so it holds no `Host`, which
    /// keeps those of a toolkit.
    pub(crate) fn new(told: &Rc<Told>, subject: Subject, read: impl Fn() -> T + 'static) -> Self {
        Self {
            told: Rc::clone(told),
            subject,
            read: Rc::new(read),
            pending: None,
            held: None,
        }
    }

    /// What `read` makes of it, of one whose value is always there.
    pub(crate) fn map<U: 'static>(self, read: impl Fn(T) -> U + 'static) -> Live<U> {
        let whole = self.read;
        Live {
            told: self.told,
            subject: self.subject,
            read: Rc::new(move || read(whole())),
            pending: None,
            held: self.held,
        }
    }

    pub(crate) fn held_by(mut self, held: Subscription) -> Self {
        self.held = Some(Rc::new(held));
        self
    }

    pub fn current(&self) -> T {
        (self.read)()
    }

    /// Runs `run` when it changes, in the editor's turn, until the subscription is dropped. It
    /// is followed until then.
    pub fn on_change(&self, run: impl Fn() + 'static) -> Subscription {
        let changes = self.told.heard.add(self.subject.clone(), Rc::new(run));
        match self.held.clone() {
            Some(held) => Subscription::new(move || drop((changes, held))),
            None => changes,
        }
    }

    /// For a toolkit: why `value`, which `current` answered, is not there yet, of what may not have
    /// arrived.
    pub fn pending<'a>(&self, value: &'a T) -> Option<&'a Pending> {
        self.pending.and_then(|pending| pending(value))
    }

    /// For a toolkit: what it keeps of this subject for the editor's life, as `make` makes it on
    /// the first read. None of what is followed only while held, or may not have arrived: each
    /// reader of those holds its own.
    pub fn kept<K: 'static>(&self, make: impl FnOnce() -> K) -> Option<Rc<K>> {
        if self.held.is_some() || self.pending.is_some() {
            return None;
        }
        let held = self.told.kept.borrow().get(&self.subject).cloned();
        let kept = held.unwrap_or_else(|| {
            let made = Rc::new(make()) as Rc<dyn Any>;
            let mut kept = self.told.kept.borrow_mut();
            kept.insert(self.subject.clone(), Rc::clone(&made));
            made
        });
        Some(kept.downcast().expect("an app has one toolkit"))
    }
}

impl<T: 'static> Live<Ready<T>> {
    /// One that may not have arrived.
    pub(crate) fn awaited(
        told: &Rc<Told>,
        subject: Subject,
        read: impl Fn() -> Ready<T> + 'static,
    ) -> Self {
        Self {
            pending: Some(|value| value.as_ref().err()),
            ..Self::new(told, subject, read)
        }
    }

    /// Waits until it arrives, or fails with why it will not.
    pub async fn load(&self) -> Result<T, String> {
        let waiting = Rc::new(Cell::new(None::<std::task::Waker>));
        let waits = Rc::clone(&waiting);
        let _heard = self.on_change(move || {
            if let Some(waker) = waits.take() {
                waker.wake();
            }
        });
        std::future::poll_fn(|context| match self.current() {
            Ok(value) => std::task::Poll::Ready(Ok(value)),
            Err(Pending::Failed(why)) => std::task::Poll::Ready(Err(why)),
            Err(Pending::Loading) => {
                waiting.set(Some(context.waker().clone()));
                std::task::Poll::Pending
            }
        })
        .await
    }
}

/// Who hears of what the host told an editor, and what of it they have yet to hear.
#[derive(Default)]
pub(crate) struct Told {
    flags: ChangeFlags,
    changed: RefCell<HashSet<Subject>>,
    heard: Callbacks<Subject, dyn Fn()>,
    /// What a toolkit keeps of each subject (`Live::kept`).
    kept: RefCell<HashMap<Subject, Rc<dyn Any>>>,
}

impl Told {
    /// A flag raised when anything changes that is told only in the editor's turn.
    pub(crate) fn flag(&self) -> Rc<Cell<bool>> {
        self.flags.flag()
    }

    pub(crate) fn raise(&self) {
        self.flags.raise();
    }

    /// The subjects a callback hears of.
    pub(crate) fn heard(&self) -> Vec<Subject> {
        self.heard.keys()
    }

    /// Notes that `subject` changed, for `tell` to say.
    pub(crate) fn note(&self, subject: Subject) {
        self.changed.borrow_mut().insert(subject);
    }

    pub(crate) fn changed(&self, subject: Subject) {
        self.note(subject);
        self.tell();
    }

    /// Tells what was noted, now or in the editor's next turn.
    pub(crate) fn tell(&self) {
        match (hooks().ready)() {
            true => self.flush(),
            false => self.raise(),
        }
    }

    pub(crate) fn flush(&self) {
        let changed = std::mem::take(&mut *self.changed.borrow_mut());
        for run in self.heard.of(&changed) {
            run();
        }
    }
}
