//! What an instance holds of another instance of its spawner's, and what it serves one
//! (`be3:sandbox`'s `Grant::Sibling`). The frames of a call made under a `Held` are told by the
//! op they are of, or that they start under, and cross to the other instance as they were
//! encoded (`be_wasm_guest_host::pipe`); of what comes back only what answers such a call is
//! taken. The other instance's end hands them to it by `Served`'s `next`, one of its own calls.

use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use be_wasm_guest_host::pipe::{Change, Crossing, End, Passed};
use be_wasm_ops::{Connection, FrameHead, Incoming, OpError, OpId, Outcome, Side, Started};
use be_wasm_sandbox_api::{held::embed::Call as HeldCall, served::embed::Call as ServedCall};

use crate::{Answer, within};

const TAKEN_BACK: &str = "the grant was taken back, or the instance that held it stopped";

/// Which end of a `Grant::Sibling` an instance is given.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Holds,
    Serves,
}

type Frames = Result<Vec<Vec<u8>>, String>;

#[derive(Default)]
pub(crate) struct Siblings {
    held: BTreeMap<String, Arc<End>>,
    /// The calls under what it holds, each `Held` among them, until no frame of the guest's can
    /// be about one any more.
    calls: HashMap<OpId, Call>,
    /// What it serves and has yet to make a `Served` of.
    serves: BTreeMap<String, Served>,
    served: BTreeMap<OpId, Served>,
    crossing: Crossing,
}

enum Call {
    /// `claims` took its start for this ahead of `route`.
    Claimed,
    /// Open at the other instance, under the grant of this name.
    Open(String),
    /// Ended, which a call under it then ends with too. The guest hears of it in its next step,
    /// or with `told` in the one it was last handed answers for, and until that step is over may
    /// still send a frame about it: from then on it starts nothing under it.
    Ended { error: OpError, told: bool },
}

struct Served {
    name: String,
    /// Its end of the pipe, until the grant is taken back and all its holder had sent is here.
    end: Option<Arc<End>>,
    /// How many messages its holder had sent as the grant was taken back, once it was.
    last: Option<u32>,
    received: Vec<Vec<u8>>,
    next: Option<(OpId, Answer<Frames>)>,
}

impl Served {
    fn new(name: String, end: Option<Arc<End>>) -> Self {
        Self {
            name,
            end,
            last: None,
            received: Vec::new(),
            next: None,
        }
    }

    fn take(&mut self, crossing: &mut Crossing) {
        if let Some(end) = &self.end {
            let taken = end.take();
            self.received.extend(taken.frames);
            crossing.took(end);
            if self.last.is_some_and(|last| taken.arrived >= last) {
                self.end = None;
            }
        }
    }

    fn answer(&mut self, connection: &mut Connection) {
        let answer = match &self.end {
            _ if !self.received.is_empty() => Ok(()),
            None => Err(TAKEN_BACK.to_owned()),
            Some(_) => return,
        };
        if let Some((_, next)) = self.next.take() {
            let (op, outcome) = next(&answer.map(|()| within(&mut self.received)));
            connection.complete(op, outcome);
        }
    }
}

impl Siblings {
    /// Gives the instance its `role`'s end of the grant `name`, or takes it back: what is open of
    /// it ends, the answers put in `ready`, at a holder now, and at a `Served` once `next` handed
    /// over all the holder had sent. One served that no `Served` was made of is gone. `step` asks
    /// for a step of the instance's.
    pub(crate) fn regrant(
        &mut self,
        name: String,
        role: Role,
        change: Change<End>,
        step: Arc<dyn Fn() + Send + Sync>,
        ready: &mut Vec<Vec<u8>>,
        connection: &mut Connection,
    ) {
        match (role, change) {
            (Role::Holds, Change::Given(end)) => {
                end.waking(step);
                self.held.insert(name, Arc::new(end));
            }
            (Role::Holds, Change::TakenBack { .. }) => self.end_held(&name, ready),
            (Role::Serves, Change::Given(end)) => {
                end.waking(step);
                self.serves
                    .insert(name.clone(), Served::new(name, Some(Arc::new(end))));
            }
            (Role::Serves, Change::TakenBack { sent }) => {
                self.serves.remove(&name);
                // One of the name taken back before may still wait for the last of its own.
                let served = self.served.values_mut();
                for served in served.filter(|held| held.name == name && held.last.is_none()) {
                    served.last = Some(sent);
                    served.take(&mut self.crossing);
                    served.answer(connection);
                }
            }
        }
    }

    fn end_held(&mut self, name: &str, ready: &mut Vec<Vec<u8>>) {
        self.held.remove(name);
        let open = self.calls.iter();
        let mut ended: Vec<OpId> = open
            .filter(|(_, call)| matches!(call, Call::Open(of) if of == name))
            .map(|(op, _)| *op)
            .collect();
        // What was started first ends last, so a call hears it before the `Held` it is under.
        ended.sort_unstable_by(|one, other| other.cmp(one));
        for op in ended {
            self.end(op, OpError::Denied, ready);
        }
    }

    fn end(&mut self, op: OpId, error: OpError, ready: &mut Vec<Vec<u8>>) {
        self.calls.insert(op, Call::Ended { error, told: false });
        ready.push(
            FrameHead::Complete {
                op,
                error: Some(error),
            }
            .frame(&[]),
        );
    }

    /// Whether the frame of `head`, which the guest sent and no part of the host's own answers, is
    /// about a call under what it holds.
    pub(crate) fn takes(&self, head: &FrameHead) -> bool {
        match *head {
            FrameHead::Start {
                op, parent, method, ..
            } => parent.is_some_and(|parent| self.calls.contains_key(&parent)) || opens(op, method),
            FrameHead::Cancel { op } | FrameHead::Credit { op, .. } => self.calls.contains_key(&op),
            FrameHead::Yield { .. } | FrameHead::Complete { .. } => false,
        }
    }

    /// Notes a frame `takes` answered for ahead of `route`.
    pub(crate) fn claim(&mut self, head: &FrameHead) {
        if let FrameHead::Start { op, .. } = head {
            self.calls.insert(*op, Call::Claimed);
        }
    }

    /// Passes on `frame`, which `takes` took, or ends the call it starts.
    pub(crate) fn route(&mut self, head: FrameHead, mut frame: Vec<u8>, ready: &mut Vec<Vec<u8>>) {
        let held = match head {
            FrameHead::Start { op, method, .. } if opens(op, method) => {
                let opened = opened(&frame);
                be_wasm_ops::scrub(&mut frame);
                opened.ok_or(OpError::Denied).map(|(name, unparented)| {
                    frame = unparented;
                    name
                })
            }
            FrameHead::Start {
                parent: Some(of), ..
            }
            | FrameHead::Cancel { op: of }
            | FrameHead::Credit { op: of, .. } => match self.calls.get(&of) {
                Some(Call::Open(name)) => Ok(name.clone()),
                Some(Call::Ended { error, .. }) => Err(*error),
                Some(Call::Claimed) | None => Err(OpError::Canceled),
            },
            _ => Err(OpError::Canceled),
        };
        let end = held.and_then(|name| match self.held.get(&name) {
            Some(end) => Ok((name, Arc::clone(end))),
            None => Err(OpError::Denied),
        });
        match (end, head) {
            (Ok((name, end)), _) => {
                if let FrameHead::Start { op, .. } = head {
                    self.calls.insert(op, Call::Open(name));
                }
                self.crossing.sent(&end, Passed::Frames(vec![frame]));
            }
            (Err(error), FrameHead::Start { op, .. }) => {
                be_wasm_ops::scrub(&mut frame);
                self.end(op, error, ready);
            }
            // About a call that ended, which the guest had yet to hear.
            (Err(_), _) => {}
        }
    }

    /// Takes in what the other instances sent, for the guest's next step: the answers to its
    /// calls in `ready`, and the calls of what it serves to a waiting `next`.
    pub(crate) fn take_arrived(&mut self, ready: &mut Vec<Vec<u8>>, connection: &mut Connection) {
        self.calls
            .retain(|_, call| !matches!(call, Call::Ended { told: true, .. }));
        let mut over = Vec::new();
        for (name, end) in &self.held {
            let taken = end.take();
            self.crossing.took(end);
            for mut frame in taken.frames {
                let head = FrameHead::of(&frame);
                let answers = match head {
                    Ok(FrameHead::Yield { op } | FrameHead::Complete { op, .. }) => {
                        matches!(self.calls.get(&op), Some(Call::Open(of)) if of == name)
                    }
                    _ => false,
                };
                if !answers {
                    be_wasm_ops::scrub(&mut frame);
                    continue;
                }
                if let Ok(FrameHead::Complete { op, .. }) = head {
                    let ended = Call::Ended {
                        error: OpError::Canceled,
                        told: false,
                    };
                    self.calls.insert(op, ended);
                }
                ready.push(frame);
            }
            if taken.ended {
                over.push(name.clone());
            }
        }
        for name in over {
            self.end_held(&name, ready);
        }
        for call in self.calls.values_mut() {
            if let Call::Ended { told, .. } = call {
                *told = true;
            }
        }
        for served in self.serves.values_mut().chain(self.served.values_mut()) {
            served.take(&mut self.crossing);
            served.answer(connection);
        }
    }

    /// What it sent since the last call, and has done with.
    pub(crate) fn take_crossing(&mut self) -> Crossing {
        std::mem::take(&mut self.crossing)
    }

    /// Whether `op` is a `Served` it made, or a `next` of one.
    pub(crate) fn serves(&self, op: OpId) -> bool {
        self.served.contains_key(&op)
            || self
                .served
                .values()
                .any(|served| matches!(served.next, Some((next, _)) if next == op))
    }

    pub(crate) fn call(&mut self, call: ServedCall, connection: &mut Connection) {
        match call {
            ServedCall::ServedNew { resource, name } => {
                let served = self.serves.remove(&name);
                let served = served.unwrap_or_else(|| Served::new(name, None));
                self.served.insert(resource.op(), served);
            }
            ServedCall::ServedNext { this, reply } => match self.served.get_mut(&this.op()) {
                Some(served) => {
                    served.take(&mut self.crossing);
                    served.next = Some((reply.op(), Box::new(move |value| reply.answer(value))));
                    served.answer(connection);
                }
                None => reply.fail(connection, OpError::Canceled),
            },
            ServedCall::ServedSend {
                this,
                reply,
                frames,
            } => {
                if let Some(Served { end: Some(end), .. }) = self.served.get(&this.op()) {
                    self.crossing.sent(end, Passed::Frames(frames));
                }
                reply.send(connection, &());
            }
        }
    }

    /// The guest canceled `op`, which `serves` said is one of these.
    pub(crate) fn canceled(&mut self, op: OpId, connection: &mut Connection) {
        if let Some(served) = self.served.remove(&op) {
            if let Some((next, _)) = served.next {
                connection.complete(next, Outcome::Err(OpError::Canceled));
            }
            if let Some(end) = served.end {
                self.crossing.sent(&end, Passed::Ended);
            }
            connection.complete(op, Outcome::ended());
            return;
        }
        for served in self.served.values_mut() {
            if matches!(served.next, Some((next, _)) if next == op) {
                served.next = None;
            }
        }
        connection.complete(op, Outcome::Err(OpError::Canceled));
    }
}

/// Whether the start of `op`, a call of `method`, makes a `Held`.
fn opens(op: OpId, method: be_wasm_ops::MethodId) -> bool {
    HeldCall::accepts(&Started::new(op, None, method, Vec::new()))
}

/// The name `frame`, which makes a `Held`, makes it with, and the frame with no parent: the
/// instance that serves it knows none.
fn opened(frame: &[u8]) -> Option<(String, Vec<u8>)> {
    let frame = be_wasm_ops::unparented_start(frame).ok()?;
    let mut read = Connection::new(Side::Host);
    read.receive(&frame).ok()?;
    let Some(Incoming::Started(started)) = read.next_event() else {
        return None;
    };
    let HeldCall::HeldNew { name, .. } = HeldCall::accept(&mut read, started)?;
    Some((name, frame))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
