//! The lane of server work beside the worker's loop (projects/be3/guides/blocks/host.md, Calls to the
//! server): what is asked of it (`crate::calls`), and version commands
//! after the loop's part of them (`version`), run one at a time in the order sent, each in a
//! task, so a server that stopped answering holds up only the lane, not the loop and the edits
//! queued in it.
//!
//! Order. A command the loop carries out waits (`defer`) while:
//! - the lane holds a block it needs (`Command::needs`), until the lane is done with it;
//! - it is not order-safe (`Command::order_safe`: it may reach blocks it does not name, as a
//!   version command reaches a whole tree), until the lane is empty;
//! - it writes what a block holds (`Command::ChangeChild` and its like), which a version command in
//!   the lane may be doing too, until that is done;
//! - a command deferred before it needs one of its blocks, or it is not order-safe and any is
//!   (`Command::goes_behind`).
//!
//! An edit from an editor (`Command::types`) waits for none of these, since only its replica takes
//! it to the device: it goes behind only what gives its block that replica or replaces what is in
//! it, and the edits before it.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    rc::Rc,
    sync::{Arc, PoisonError},
};

use std::sync::Mutex;
use uuid::Uuid;

use super::{Command, Peer, Shared, Store, Tasks};
use crate::calls::{At, Call};
use crate::version::{Context, LoopCalls, Objects, Reach, Versions};

#[derive(Default)]
pub(super) struct Served {
    /// Held by the command that runs, so they reach the server in the order they were sent.
    lane: Rc<tokio::sync::Mutex<()>>,
    /// Commands in the lane, running or waiting their turn.
    in_lane: Rc<Cell<usize>>,
    /// Version commands in the lane.
    versions: Rc<Cell<usize>>,
    /// The blocks the lane's commands need, counted, until each command ends.
    holding: Rc<RefCell<HashMap<Uuid, usize>>>,
    /// Commands for the loop that wait (see the module's doc).
    deferred: Rc<RefCell<VecDeque<Command>>>,
    /// Commands that ask the server, sent while the device attached: they wait for that to end.
    held: Vec<Command>,
    /// The trees and commits the loop's statuses and the lane's version commands share.
    objects: Objects,
}

impl Served {
    /// The trees and commits each version command reads and writes, for the loop's `Versions`.
    pub(super) fn objects(&self) -> Objects {
        self.objects.clone()
    }

    /// Hands `call` to the lane; it counts as unsynced (`Shared::serving`) until it ends.
    pub(super) fn call(&mut self, Call { ask, work }: Call, at: At) {
        let (peer, shared, tasks) = (
            Arc::clone(&at.peer),
            Arc::clone(&at.shared),
            at.tasks.clone(),
        );
        let holds = ask.block.filter(|_| !ask.tree);
        let needs = holds.into_iter().collect();
        self.run(&at.shared.clone(), &at.tasks.clone(), needs, async move {
            if let Some(block) = holds {
                tasks.sent(&peer, &shared, Some(block)).await;
            }
            if let Some(sent) = work(Ok(at)).await {
                super::not_done(&shared, ask.asked_for, sent);
            }
            // What it changed (a revoke's rotation, the keys it asked for) may let a change a
            // drain beside it failed to send go now.
            tasks.drain_missed(&peer, &shared);
        });
    }

    /// Hands a version command to the lane, after the loop asked the open replicas to seal
    /// (`Ran::version`): it waits until they have (`sealed`) and the outbox is sent, since it
    /// reads a whole tree from the server, then runs, reaching the replicas through the loop
    /// (`calls`). With no command, what one that was stopped left of the checkout `block` is
    /// finished.
    pub(super) fn version(
        &mut self,
        peer: &Arc<Peer<Store>>,
        shared: &Arc<Mutex<Shared>>,
        tasks: &Tasks,
        calls: &LoopCalls,
        block: Uuid,
        command: Option<be_sdk_api::VersionCommand>,
        sealed: impl Future<Output = ()> + 'static,
    ) {
        let (peer, shared, served_tasks, calls, objects) = (
            Arc::clone(peer),
            Arc::clone(shared),
            tasks.clone(),
            calls.clone(),
            self.objects.clone(),
        );
        let versions = Rc::clone(&self.versions);
        versions.set(versions.get() + 1);
        // The busy flag set by `Ran::version` lives in this stack's `Shared`: a task dropped
        // with the stack (stopped or restarted) cannot leave it set on the next, which starts
        // from a fresh `Shared`.
        self.run(&shared.clone(), tasks, vec![block], async move {
            sealed.await;
            served_tasks.sent(&peer, &shared, None).await;
            let outcome = Versions::sharing(objects)
                .run(
                    &mut Context {
                        peer: &peer,
                        shared: &shared,
                        replicas: Reach::Loop(&calls),
                    },
                    block,
                    command,
                )
                .await;
            super::set_busy(&shared, block, false, outcome.err());
            versions.set(versions.get() - 1);
        });
    }

    fn run(
        &mut self,
        shared: &Arc<Mutex<Shared>>,
        tasks: &Tasks,
        needs: Vec<Uuid>,
        work: impl Future<Output = ()> + 'static,
    ) {
        {
            let mut holding = self.holding.borrow_mut();
            for block in &needs {
                *holding.entry(*block).or_default() += 1;
            }
        }
        self.in_lane.set(self.in_lane.get() + 1);
        shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .serving += 1;
        let (lane, holding, in_lane, shared) = (
            Rc::clone(&self.lane),
            Rc::clone(&self.holding),
            Rc::clone(&self.in_lane),
            Arc::clone(shared),
        );
        tasks.spawn(async move {
            let _turn = lane.lock().await;
            work.await;
            {
                let mut holding = holding.borrow_mut();
                for block in needs {
                    if let Some(count) = holding.get_mut(&block) {
                        *count -= 1;
                        if *count == 0 {
                            holding.remove(&block);
                        }
                    }
                }
            }
            in_lane.set(in_lane.get() - 1);
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .serving -= 1;
            crate::changes::wake();
        });
    }

    /// The command back when it may run now (see the module's doc); otherwise it waits, and
    /// `runnable` hands it back once it may.
    pub(super) fn defer(&mut self, command: Command) -> Option<Command> {
        let behind = (self.deferred.borrow().iter()).any(|earlier| command.goes_behind(earlier));
        if !behind && !self.waits(&command) {
            return Some(command);
        }
        self.deferred.borrow_mut().push_back(command);
        None
    }

    /// Keeps `command` until the device attached, or failed to (`release`).
    pub(super) fn hold(&mut self, command: Command) {
        self.held.push(command);
    }

    pub(super) fn held(&self) -> usize {
        self.held.len()
    }

    pub(super) fn release(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.held)
    }

    /// Whether no command runs in the lane, nor waits its turn or for the device to attach.
    pub(super) fn is_empty(&self) -> bool {
        self.in_lane.get() == 0 && self.deferred() == 0 && self.held.is_empty()
    }

    pub(super) fn waiting(&self) -> std::cell::Ref<'_, VecDeque<Command>> {
        self.deferred.borrow()
    }

    /// Commands for the loop that wait their turn: sent, but not yet carried out.
    pub(super) fn deferred(&self) -> usize {
        self.deferred.borrow().len()
    }

    /// Whether something the person made waits (`Command::makes`).
    pub(super) fn makes(&self) -> bool {
        self.deferred.borrow().iter().any(Command::makes)
    }

    pub(super) fn runnable(&mut self) -> Vec<Command> {
        let mut runnable = Vec::new();
        let mut waiting = VecDeque::new();
        for command in self.deferred.take() {
            let behind = waiting.iter().any(|earlier| command.goes_behind(earlier));
            match behind || self.waits(&command) {
                true => waiting.push_back(command),
                false => runnable.push(command),
            }
        }
        *self.deferred.borrow_mut() = waiting;
        runnable
    }

    /// Whether a command in the lane needs `block`: what it changes there (a key it rotates, a
    /// parent it moves) is not settled until it ends.
    pub(super) fn holds_block(&self, block: Uuid) -> bool {
        self.holding.borrow().contains_key(&block)
    }

    fn waits(&self, command: &Command) -> bool {
        if !command.order_safe() && self.in_lane.get() > 0 {
            return true;
        }
        if command.types() {
            return false;
        }
        let writes = matches!(
            command,
            Command::ChangeChild { .. } | Command::Replace { .. }
        );
        if writes && self.versions.get() > 0 {
            return true;
        }
        let holding = self.holding.borrow();
        command
            .needs()
            .iter()
            .any(|block| holding.contains_key(block))
    }
}

#[cfg(test)]
mod tests;
