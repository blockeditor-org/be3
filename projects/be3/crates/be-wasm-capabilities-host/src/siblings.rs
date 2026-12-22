//! What an instance holds of another instance of its spawner's, and what it serves one
//! (`be3:sandbox`'s `Grant::Sibling`). The frames of a call made under a `Held` are told by the
//! op they are of, or that they start under, and cross to the other instance as they were
//! encoded (`be_wasm_guest_host::pipe`); of what comes back only what answers such a call is
//! taken. The other instance's end hands them to it by `Served`'s `next`, one of its own calls.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

use be_wasm_guest_host::pipe::{Crossing, End, Passed};
use be_wasm_ops::{Connection, Frame, FrameHead, Incoming, OpError, OpId, Outcome, Side, Started};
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
    /// The calls under what it holds not answered yet, each `Held` among them.
    open: HashMap<OpId, Open>,
    /// Those `claims` took for this ahead of `route`.
    claimed: HashSet<OpId>,
    /// Those that ended `Denied` as the guest's last step was routed, which later frames of that
    /// step may be about.
    denied: HashSet<OpId>,
    /// Each `Held` that ended `Denied`, which the guest may keep and still start calls under.
    ended: HashSet<OpId>,
    /// What it serves and has yet to make a `Served` of.
    serves: BTreeMap<String, Arc<End>>,
    served: BTreeMap<OpId, Served>,
    crossing: Crossing,
}

struct Open {
    /// The grant's name.
    of: String,
    /// Whether it is the `Held` itself.
    held: bool,
}

struct Served {
    name: String,
    /// Its end of the pipe, until the grant is taken back.
    end: Option<Arc<End>>,
    received: Vec<Vec<u8>>,
    next: Option<(OpId, Answer<Frames>)>,
}

impl Served {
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
    /// it ends, the answers put in `ready`. `step` asks for a step of the instance's.
    pub(crate) fn regrant(
        &mut self,
        name: String,
        role: Role,
        end: Option<End>,
        step: Arc<dyn Fn() + Send + Sync>,
        ready: &mut Vec<Vec<u8>>,
        connection: &mut Connection,
    ) {
        let end = end.map(|end| {
            end.waking(step);
            Arc::new(end)
        });
        match (role, end) {
            (Role::Holds, Some(end)) => {
                self.held.insert(name, end);
            }
            (Role::Holds, None) => self.end_held(&name, ready),
            (Role::Serves, Some(end)) => {
                self.serves.insert(name, end);
            }
            (Role::Serves, None) => {
                self.serves.remove(&name);
                for served in self.served.values_mut().filter(|held| held.name == name) {
                    served.end = None;
                    served.answer(connection);
                }
            }
        }
    }

    fn end_held(&mut self, name: &str, ready: &mut Vec<Vec<u8>>) {
        self.held.remove(name);
        let ended = self.open.extract_if(|_, open| open.of == name);
        let mut ended: Vec<(OpId, bool)> = ended.map(|(op, open)| (op, open.held)).collect();
        // What was started first ends last, so a call hears it before the `Held` it is under.
        ended.sort_unstable_by(|one, other| other.cmp(one));
        for (op, held) in ended {
            self.deny(op, held, ready);
        }
    }

    fn deny(&mut self, op: OpId, held: bool, ready: &mut Vec<Vec<u8>>) {
        match held {
            true => self.ended.insert(op),
            false => self.denied.insert(op),
        };
        ready.push(be_wasm_ops::encode_frame(&Frame::Complete {
            op,
            outcome: Outcome::Err(OpError::Denied),
        }));
    }

    fn holds(&self, op: OpId) -> bool {
        self.open.contains_key(&op)
            || self.claimed.contains(&op)
            || self.denied.contains(&op)
            || self.ended.contains(&op)
    }

    /// Whether the frame of `head`, which the guest sent and no part of the host's own answers, is
    /// about a call under what it holds.
    pub(crate) fn takes(&self, head: &FrameHead) -> bool {
        match *head {
            FrameHead::Start {
                op, parent, method, ..
            } => parent.is_some_and(|parent| self.holds(parent)) || opens(op, method),
            FrameHead::Cancel { op } | FrameHead::Credit { op } => self.holds(op),
            FrameHead::Yield { .. } | FrameHead::Complete { .. } => false,
        }
    }

    /// Notes a frame `takes` answered for ahead of `route`.
    pub(crate) fn claim(&mut self, head: &FrameHead) {
        if let FrameHead::Start { op, .. } = head {
            self.claimed.insert(*op);
        }
    }

    pub(crate) fn unclaim(&mut self) {
        self.claimed.clear();
    }

    /// Passes on `frame`, which `takes` took, or ends the call it starts.
    pub(crate) fn route(&mut self, head: FrameHead, mut frame: Vec<u8>, ready: &mut Vec<Vec<u8>>) {
        let held = matches!(head, FrameHead::Start { op, method, .. } if opens(op, method));
        let name = match head {
            FrameHead::Start { .. } if held => {
                let opened = opened(&frame);
                be_wasm_ops::scrub(&mut frame);
                opened.map(|(name, unparented)| {
                    frame = unparented;
                    name
                })
            }
            FrameHead::Start { parent, .. } => {
                parent.and_then(|parent| Some(self.open.get(&parent)?.of.clone()))
            }
            _ => self.open.get(&head.op()).map(|open| open.of.clone()),
        };
        let end = name
            .as_ref()
            .and_then(|name| self.held.get(name))
            .map(Arc::clone);
        match (end, name) {
            (Some(end), Some(of)) => {
                if let FrameHead::Start { op, .. } = head {
                    self.open.insert(op, Open { of, held });
                }
                self.crossing.sent(&end, Passed::Frames(vec![frame]));
            }
            _ => {
                be_wasm_ops::scrub(&mut frame);
                match head {
                    FrameHead::Start { op, .. } => self.deny(op, held, ready),
                    // It let go of a `Held` that had ended.
                    _ => _ = self.ended.remove(&head.op()),
                }
            }
        }
    }

    /// Takes in what the other instances sent, for the guest's next step: the answers to its
    /// calls in `ready`, and the calls of what it serves to a waiting `next`.
    pub(crate) fn take_arrived(&mut self, ready: &mut Vec<Vec<u8>>, connection: &mut Connection) {
        self.denied.clear();
        let mut over = Vec::new();
        for (name, end) in &self.held {
            let (frames, ended) = end.take();
            self.crossing.took(end);
            for mut frame in frames {
                let answers = match FrameHead::of(&frame) {
                    Ok(FrameHead::Yield { op }) => {
                        self.open.get(&op).is_some_and(|open| open.of == *name)
                    }
                    Ok(FrameHead::Complete { op })
                        if self.open.get(&op).is_some_and(|open| open.of == *name) =>
                    {
                        self.open.remove(&op);
                        true
                    }
                    _ => false,
                };
                match answers {
                    true => ready.push(frame),
                    false => be_wasm_ops::scrub(&mut frame),
                }
            }
            if ended {
                over.push(name.clone());
            }
        }
        for name in over {
            self.end_held(&name, ready);
        }
        for served in self.served.values_mut() {
            if let Some(end) = &served.end {
                served.received.extend(end.take().0);
                self.crossing.took(end);
            }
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
                let served = Served {
                    end: self.serves.remove(&name),
                    name,
                    received: Vec::new(),
                    next: None,
                };
                self.served.insert(resource.op(), served);
            }
            ServedCall::ServedNext { this, reply } => match self.served.get_mut(&this.op()) {
                Some(served) => {
                    if let Some(end) = &served.end {
                        served.received.extend(end.take().0);
                        self.crossing.took(end);
                    }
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
