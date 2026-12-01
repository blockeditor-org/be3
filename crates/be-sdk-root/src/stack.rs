//! The block stack's instance, which a root spawns with its grants and talks `be3:stack` to
//! (plans/host_as_platform_adapter.md, 5d3c): a staged app whose manifest says `"stack": true`
//! (crates/be-host-stack-instance), granted a directory of its own (`STACK_FILES`), timers, the
//! network and the sandbox, for its type modules. The root speaks to it as the host of its
//! calls: a connection of its own over the instance's frames.

use std::{
    cell::RefCell,
    collections::HashMap,
    future::poll_fn,
    rc::Rc,
    task::{Poll, Waker},
};

use be_wasm_ops::{Connection, Incoming, OpId, Outcome, Side, Ticket, wire::Decode};
use be_wasm_sandbox_api::{
    guest::sandbox::Instance,
    sandbox::{Config, Grant, Source, StagedModule},
};
use be_wasm_stack_api::{SavingState, StartConfig, embed::exports::stack};

/// The directory the host keeps for the stack under its own, preopened to it as `/data`.
pub const STACK_FILES: &str = "stack";

/// The most bytes the stack's memory may hold.
const STACK_MEMORY: u64 = 2 << 30;

/// The block stack's instance, held while the root holds it: dropping the last stops it at
/// once, so a root stops it first (`stop`) to keep what its open blocks hold.
#[derive(Clone)]
pub struct Stack(Rc<Spoken>);

struct Spoken {
    instance: Instance,
    connection: RefCell<Connection>,
    /// The calls made of it, by op, until it answers each: its answer once it did, and the
    /// task awaiting it.
    calls: RefCell<HashMap<OpId, Answering>>,
    /// Why it stopped, once it did, which every call then fails with.
    failure: RefCell<Option<String>>,
}

/// A call waited on, whose entry goes with the wait.
struct Waiting<'a>(&'a Spoken, OpId);

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.calls.borrow_mut().remove(&self.1);
    }
}

#[derive(Default)]
struct Answering {
    outcome: Option<Outcome>,
    waker: Option<Waker>,
}

impl Stack {
    /// Spawns the staged app `app`'s module `module`, the block stack's instance, with its
    /// grants, hearing what it sends from then on.
    pub fn spawn(app: &str, module: &str) -> Self {
        let instance = Instance::new(
            Source::App(StagedModule {
                app: app.to_owned(),
                module: module.to_owned(),
            }),
            Config {
                name: app.to_owned(),
                memory_limit: STACK_MEMORY,
                grants: vec![
                    Grant::Files(STACK_FILES.to_owned()),
                    Grant::Timers,
                    Grant::Net,
                    Grant::Sandbox,
                ],
            },
        );
        let stack = Self(Rc::new(Spoken {
            instance,
            connection: RefCell::new(Connection::new(Side::Host)),
            calls: RefCell::default(),
            failure: RefCell::default(),
        }));
        stack.listen();
        stack
    }

    /// Starts its stack for `config` (`be3:stack`'s `start`).
    pub async fn start(&self, config: StartConfig) -> Result<(), String> {
        let ticket = stack::start(&mut self.0.connection.borrow_mut(), config);
        self.call(ticket).await
    }

    /// Whether the person's changes are saved, once it differs from the generation `seen`.
    pub async fn saving(&self, seen: u64) -> Result<SavingState, String> {
        let ticket = stack::saving(&mut self.0.connection.borrow_mut(), seen);
        self.call(ticket).await
    }

    /// Stops its stack, answering once what its open blocks held is kept, so the root may let
    /// it go.
    pub async fn stop(&self) -> Result<(), String> {
        let ticket = stack::stop(&mut self.0.connection.borrow_mut());
        self.call(ticket).await
    }

    /// Why it stopped, if it did.
    pub fn failure(&self) -> Option<String> {
        self.0.failure.borrow().clone()
    }

    /// Sends the call `ticket` started and waits for its answer.
    async fn call<T, S: Decode<T>>(&self, ticket: Ticket<T, S>) -> Result<T, String> {
        let op = ticket.op();
        self.0.calls.borrow_mut().insert(op, Answering::default());
        // Let go of however the wait ends: answered, failed or dropped.
        let _waiting = Waiting(&self.0, op);
        self.send();
        let outcome = poll_fn(|context| {
            if let Some(failure) = &*self.0.failure.borrow() {
                return Poll::Ready(Err(failure.clone()));
            }
            let mut calls = self.0.calls.borrow_mut();
            let Some(answering) = calls.get_mut(&op) else {
                return Poll::Ready(Err("the call was let go of".to_owned()));
            };
            match answering.outcome.take() {
                Some(outcome) => Poll::Ready(Ok(outcome)),
                None => {
                    answering.waker = Some(context.waker().clone());
                    Poll::Pending
                }
            }
        })
        .await?;
        ticket
            .decode(outcome)
            .map_err(|error| format!("the stack did not answer: {error:?}"))
    }

    /// Sends what was called of it since.
    fn send(&self) {
        let frames = self.0.connection.borrow_mut().take_outbound();
        if frames.is_empty() {
            return;
        }
        let sent = self.0.instance.send(frames);
        let stack = Rc::downgrade(&self.0);
        be_wasm_ops::guest::spawn(async move {
            if let Err(error) = sent.await
                && let Some(stack) = stack.upgrade()
            {
                Self(stack).fail(format!("the sandbox answered {error:?}"));
            }
        });
    }

    /// Hears what it sends until it stops or is let go of: the answers to the root's calls.
    fn listen(&self) {
        let stack = Rc::downgrade(&self.0);
        be_wasm_ops::guest::spawn(async move {
            loop {
                let Some(spoken) = stack.upgrade() else {
                    return;
                };
                let next = spoken.instance.next();
                drop(spoken);
                let heard = next.await;
                let Some(spoken) = stack.upgrade() else {
                    return;
                };
                let stack = Self(spoken);
                match heard {
                    Ok(Ok(frames)) => stack.heard(frames),
                    Ok(Err(why)) => return stack.fail(why),
                    Err(error) => return stack.fail(format!("the sandbox answered {error:?}")),
                }
            }
        });
    }

    /// Takes in what it sent: the answers to the root's calls, and what the connection says
    /// back of its own (a credit), which goes out with the next call.
    fn heard(&self, frames: Vec<Vec<u8>>) {
        let mut connection = self.0.connection.borrow_mut();
        for frame in frames {
            if let Err(error) = connection.receive(&frame) {
                drop(connection);
                return self.fail(format!(
                    "the stack sent a frame that does not decode: {error:?}"
                ));
            }
        }
        while let Some(event) = connection.next_event() {
            if let Incoming::Completed { op, outcome } = event
                && let Some(answering) = self.0.calls.borrow_mut().get_mut(&op)
            {
                answering.outcome = Some(outcome);
                if let Some(waker) = answering.waker.take() {
                    waker.wake();
                }
            }
        }
        drop(connection);
        self.send();
    }

    /// It stopped for `why`: every call waiting fails with it, and every call after.
    fn fail(&self, why: String) {
        self.0.failure.borrow_mut().get_or_insert(why);
        for answering in self.0.calls.borrow_mut().values_mut() {
            if let Some(waker) = answering.waker.take() {
                waker.wake();
            }
        }
    }
}
