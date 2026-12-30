use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use be_lib_geometry::{Rect, Vec2};
use be_sdk_api::blocks::{ChannelEvent, MemberEvent, ShowRequest};
use be_sdk_api::{SearchLocation, ShellDialog, ViewId};
use uuid::Uuid;

use crate::state::Subscription;
use crate::toolkit::hooks;

/// What another app asked the shell.
#[derive(Clone)]
pub enum ShellRequest {
    /// To show a block, a panel of the host's, or a block's version history.
    Show(ShowRequest),
    /// To open a dialog about a block.
    Dialog(Uuid, ShellDialog),
}

/// What happened to an editor that a callback hears.
#[derive(Default)]
pub(crate) struct Happened {
    pub(crate) reveals: Events<SearchLocation>,
    pub(crate) resizes: Events<Vec2>,
    pub(crate) members: Events<MemberEvent>,
    pub(crate) channel: Events<ChannelEvent>,
    pub(crate) requests: Events<ShellRequest>,
    pub(crate) menu_picks: Events<(ViewId, String, Option<Rect>)>,
    pub(crate) dismissals: Events<()>,
}

impl Happened {
    /// Tells the callbacks what came: in the editor's turn. `settle` runs before each event is
    /// told (`Events::tell`).
    pub(crate) fn tell(&self, settle: fn()) {
        self.reveals.tell(settle);
        self.resizes.tell(settle);
        self.members.tell(settle);
        self.channel.tell(settle);
        self.requests.tell(settle);
        self.menu_picks.tell(settle);
        self.dismissals.tell(settle);
    }
}

/// Events of one kind, in the order they came, each of which every callback set hears once. They
/// are kept while none is set, for the first one set. A host component's pass, an export and a
/// creation run the callbacks with no document.
pub(crate) struct Events<T>(Rc<RefCell<Queue<T>>>);

struct Queue<T> {
    waiting: VecDeque<T>,
    heard: Vec<(u64, Rc<dyn Fn(T)>)>,
    next: u64,
}

impl<T> Default for Events<T> {
    fn default() -> Self {
        Self(Rc::new(RefCell::new(Queue {
            waiting: VecDeque::new(),
            heard: Vec::new(),
            next: 0,
        })))
    }
}

impl<T: Clone + 'static> Events<T> {
    /// `event` came, which the next `tell` tells.
    pub(crate) fn came(&self, event: T) {
        self.0.borrow_mut().waiting.push_back(event);
    }

    /// `event` came, which means that those before it no longer matter.
    pub(crate) fn came_last(&self, event: T) {
        let mut queue = self.0.borrow_mut();
        queue.waiting.clear();
        queue.waiting.push_back(event);
    }

    /// Runs `run` with each event told from now on, until the subscription is dropped. The first
    /// one set hears those kept before this returns.
    pub(crate) fn on(&self, run: impl Fn(T) + 'static) -> Subscription {
        let scope = (hooks().scope)();
        let run = move |event: T| scope(&|| run(event.clone()));
        let mut queue = self.0.borrow_mut();
        let (id, first) = (queue.next, queue.heard.is_empty());
        queue.next += 1;
        queue.heard.push((id, Rc::new(run)));
        drop(queue);
        if first {
            self.tell(|| {});
        }
        let held = Rc::downgrade(&self.0);
        Subscription::new(move || {
            let Some(queue) = held.upgrade() else {
                return;
            };
            let mut queue = queue.borrow_mut();
            let gone = queue.heard.iter().position(|(heard, _)| *heard == id);
            let gone = gone.map(|at| queue.heard.remove(at));
            // What it held may hold a callback of this queue's.
            drop(queue);
            drop(gone);
        })
    }

    /// Tells what waits, while anyone hears it. `settle` runs before each event finds who does:
    /// it takes in what came before that event, which may take one away or set another.
    pub(crate) fn tell(&self, settle: fn()) {
        while self.waits() {
            settle();
            let Some((event, ids)) = self.next() else {
                break;
            };
            for id in ids {
                // One another dropped meanwhile hears it no more.
                let queue = self.0.borrow();
                let run = queue.heard.iter().find(|(heard, _)| *heard == id);
                let run = run.map(|(_, run)| Rc::clone(run));
                drop(queue);
                if let Some(run) = run {
                    run(event.clone());
                }
            }
        }
    }

    /// Whether a callback is set.
    pub(crate) fn has_listener(&self) -> bool {
        !self.0.borrow().heard.is_empty()
    }

    /// Drops what waits, while no callback is set. Whether anything did.
    pub(crate) fn forget_unheard(&self) -> bool {
        let mut queue = self.0.borrow_mut();
        queue.heard.is_empty() && !std::mem::take(&mut queue.waiting).is_empty()
    }

    fn waits(&self) -> bool {
        let queue = self.0.borrow();
        !queue.heard.is_empty() && !queue.waiting.is_empty()
    }

    /// The oldest event and who hears it, while anyone does.
    fn next(&self) -> Option<(T, Vec<u64>)> {
        let mut queue = self.0.borrow_mut();
        let ids: Vec<u64> = queue.heard.iter().map(|(id, _)| *id).collect();
        match ids.is_empty() {
            true => None,
            false => Some((queue.waiting.pop_front()?, ids)),
        }
    }
}

#[cfg(test)]
mod tests;
