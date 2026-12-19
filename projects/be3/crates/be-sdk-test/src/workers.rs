use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    rc::Rc,
};

use be_sdk_api::ops::{Connection, OpError, OpId, Outcome};
use be_sdk_beui::worker::{Hosted, Work};
use be_wasm_sandbox_api::{embed::sandbox::Call, sandbox::Source};

/// A served worker (`Hosted`), as the frames it takes and sends.
type Step = Box<dyn FnMut(Vec<Vec<u8>>, &mut Vec<Vec<u8>>) -> Result<(), String>>;

type Start = fn(&mut Vec<Vec<u8>>) -> Result<Step, String>;

fn start<W: Work>(outbound: &mut Vec<Vec<u8>>) -> Result<Step, String> {
    let mut hosted = Hosted::<W>::start(outbound)?;
    Ok(Box::new(move |frames, outbound| {
        hosted.step(frames, outbound)
    }))
}

type Frames = Result<Vec<Vec<u8>>, String>;

/// A `next` the editor waits on: its op, and how to answer it.
type Next = (OpId, Box<dyn FnOnce(&Frames) -> (OpId, Outcome)>);

/// Why a test's editor may not compile a module: a test serves only the workers it names
/// (`BeuiTest::serve_worker`), each in its own instance, which a module from bytes is not.
const NO_COMPILES: &str =
    "an editor test compiles no module from bytes: it serves only the workers it names";

/// Why a test's worker is given or loses no grant while it runs: it is spawned with none.
const NO_GRANTS: &str = "an editor test's worker holds no grants to change";

/// The workers an editor spawned (be_sdk::worker), served as the host serves an app's, but each
/// in the test's own instance (`Hosted`), so a job is done by the time the editor next steps.
/// A test names the workers it serves with `BeuiTest::serve_worker`. Its bookkeeping (an instance
/// per resource, frames held until a `next` asks, a stop answering every `next` after) follows
/// `be_wasm_sandbox_host::Server`'s, which serves the same calls for real: change both together.
#[derive(Default)]
pub(crate) struct Workers {
    served: HashMap<String, Start>,
    running: BTreeMap<OpId, Running>,
}

struct Running {
    /// The worker, or why it could not start or stopped.
    work: Result<Step, String>,
    sent: Vec<Vec<u8>>,
    next: Option<Next>,
    /// The editor's `settled` calls, answered with its next `next` (`answer`).
    settling: Vec<OpId>,
}

impl Workers {
    pub(crate) fn serve<W: Work>(&mut self, module: &str) {
        self.served.insert(module.to_owned(), start::<W>);
    }

    /// Takes one of the editor's sandbox calls.
    fn call(&mut self, call: Call, connection: &mut Connection) {
        match call {
            Call::Compile { reply, .. } => {
                let refused: Result<[u8; 32], String> = Err(NO_COMPILES.to_owned());
                reply.send(connection, &refused);
            }
            Call::InstanceNew {
                resource, source, ..
            } => {
                let mut sent = Vec::new();
                let work = match source {
                    Source::App(staged) if staged.app.is_empty() => {
                        match self.served.get(&staged.module) {
                            Some(start) => start(&mut sent),
                            None => Err(format!(
                                "the test serves no worker {}: serve it with BeuiTest::serve_worker",
                                staged.module
                            )),
                        }
                    }
                    _ => Err("an app may spawn only its own workers".to_owned()),
                };
                self.running.insert(
                    resource.op(),
                    Running {
                        work,
                        sent,
                        next: None,
                        settling: Vec::new(),
                    },
                );
            }
            Call::InstanceSend {
                this,
                reply,
                frames,
            } => {
                if let Some(running) = self.running.get_mut(&this.op())
                    && let Ok(work) = &mut running.work
                    && let Err(failure) = work(frames, &mut running.sent)
                {
                    running.work = Err(failure);
                }
                reply.send(connection, &());
            }
            // A test's worker starts as it is made, so it is answered at once.
            Call::InstanceStarted { this, reply } => match self.running.get(&this.op()) {
                Some(running) => {
                    let started: Result<(), String> =
                        running.work.as_ref().map(|_| ()).map_err(Clone::clone);
                    reply.send(connection, &started);
                }
                None => reply.fail(connection, OpError::Canceled),
            },
            // A test's worker holds no grants, so none is given or taken back while it runs.
            Call::InstanceGrant { reply, .. } => {
                let refused: Result<(), String> = Err(NO_GRANTS.to_owned());
                reply.send(connection, &refused);
            }
            Call::InstanceRevoke { reply, .. } => {
                let refused: Result<(), String> = Err(NO_GRANTS.to_owned());
                reply.send(connection, &refused);
            }
            Call::InstanceNext { this, reply } => match self.running.get_mut(&this.op()) {
                Some(running) => {
                    running.next = Some((reply.op(), Box::new(move |value| reply.answer(value))));
                }
                None => reply.fail(connection, OpError::Canceled),
            },
            // A test's worker does its work as it is sent it, so it is settled by the time the
            // editor is answered (`answer`).
            Call::InstanceSettled { this, reply } => match self.running.get_mut(&this.op()) {
                Some(running) => running.settling.push(reply.op()),
                None => reply.fail(connection, OpError::Canceled),
            },
        }
    }

    /// Answers each `next` the editor waits on that has something to answer.
    fn answer(&mut self, connection: &mut Connection) {
        for running in self.running.values_mut() {
            let answer = match &running.work {
                _ if running.next.is_none() => continue,
                _ if !running.sent.is_empty() => Ok(std::mem::take(&mut running.sent)),
                Err(failure) => Err(failure.clone()),
                Ok(_) => continue,
            };
            if let Some((_, next)) = running.next.take() {
                let (op, outcome) = next(&answer);
                connection.complete(op, outcome);
            }
        }
        for running in self.running.values_mut() {
            for op in running.settling.drain(..) {
                connection.complete(
                    op,
                    Outcome::returned_as::<be_sdk_api::ops::wire::Plain, _>(&()),
                );
            }
        }
    }

    /// An op the editor canceled: a worker it dropped stops, and a `next` it no longer waits for
    /// is answered as canceled. Answers whether the op was a worker's.
    fn canceled(&mut self, op: OpId, connection: &mut Connection) -> bool {
        if let Some(running) = self.running.remove(&op) {
            if let Some((next, _)) = running.next {
                connection.complete(next, Outcome::Err(OpError::Canceled));
            }
            for settled in running.settling {
                connection.complete(settled, Outcome::Err(OpError::Canceled));
            }
            connection.complete(op, Outcome::ended());
            return true;
        }
        for running in self.running.values_mut() {
            if running.next.as_ref().is_some_and(|(next, _)| *next == op) {
                running.next = None;
                connection.complete(op, Outcome::Err(OpError::Canceled));
                return true;
            }
            if let Some(at) = running.settling.iter().position(|settled| *settled == op) {
                running.settling.remove(at);
                connection.complete(op, Outcome::Err(OpError::Canceled));
                return true;
            }
        }
        false
    }
}

/// The test's workers as the editor's wire serves them (`Sandbox`), while the test still names
/// the workers it serves (`BeuiTest::serve_worker`).
#[derive(Clone, Default)]
pub(crate) struct Shared(pub(crate) Rc<RefCell<Workers>>);

impl be_sdk_app_host::sandbox::Sandbox for Shared {
    fn call(&mut self, call: Call, connection: &mut Connection) {
        self.0.borrow_mut().call(call, connection);
    }

    fn canceled(&mut self, op: OpId, connection: &mut Connection) -> bool {
        self.0.borrow_mut().canceled(op, connection)
    }

    fn poll(&mut self, connection: &mut Connection) {
        self.0.borrow_mut().answer(connection);
    }

    fn stop(self: Box<Self>, why: &str, connection: &mut Connection) {
        let mut workers = self.0.borrow_mut();
        for running in std::mem::take(&mut workers.running).into_values() {
            if let Some((_, next)) = running.next {
                let (op, outcome) = next(&Err(why.to_owned()));
                connection.complete(op, outcome);
            }
            for settled in running.settling {
                connection.complete(
                    settled,
                    Outcome::returned_as::<be_sdk_api::ops::wire::Plain, _>(&()),
                );
            }
        }
    }
}
