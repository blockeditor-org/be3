//! One editor's connection, from the host that serves its content: what the app asks under the
//! editor's grant (`be3:sandbox`'s `held`), and what the host answers. The app starts every op
//! on it, so the host only ever answers.
use be_lib_stable_hash::{HashMap, HashSet};
use std::collections::BTreeMap;

use be_wasm_sandbox_api::held::embed::Call as HeldCall;

use crate::calls::{EditorAnswer, EditorCall, EditorHeard};
use be_sdk_api::ChildStatus;
use be_sdk_api::EditorContext;
use be_sdk_api::Opening;
use be_sdk_api::ReplicaFrame;
use be_sdk_api::blocks::embed as blocks;
use be_sdk_api::debug::debug::embed::Call as DebugCall;
use be_sdk_api::editor_app as embed;
use be_sdk_api::host_services::embed as host_services;
use be_sdk_api::network::embed as network;
use be_sdk_api::ops::Carried;
use be_sdk_api::ops::Connection;
use be_sdk_api::ops::Incoming;
use be_sdk_api::ops::MethodId;
use be_sdk_api::ops::OpError;
use be_sdk_api::ops::OpId;
use be_sdk_api::ops::Outcome;
use be_sdk_api::ops::Producer;
use be_sdk_api::ops::Reply;
use be_sdk_api::ops::Side;
use be_sdk_api::ops::Started;
use be_sdk_api::ops::watch::{Encoded, Watch};
use be_sdk_api::shell::embed::Call as ShellCall;
use be_sdk_api::shell_types::EditorEvent;

mod events;

use events::{Ask, Events};

/// An editor's wire. The ops of all an app's editors are the app's own, which numbers them on
/// one counter, so no two of its editors' wires ever carry the same op.
pub struct EditorWire {
    connection: Connection,
    /// The grant as the app holds it now (`held`): every call of the editor is under it.
    held: Option<OpId>,
    /// What the editor opens as, once told (`open`).
    opening: Option<Opening>,
    /// The app's ask for it (`shell.opening`), while there is none to answer.
    opens: Option<Reply<Opening>>,
    /// The latest op the app started on it.
    taken: OpId,
    extensions: Vec<String>,
    offered: fn(&str) -> bool,
    child_statuses: Watch<Vec<ChildStatus>>,
    context: Watch<EditorContext>,
    events: Events,
    published: HashMap<OpId, (MethodId, Watch<Encoded>)>,
    /// The watches, replicas, previews and fetches the app holds open.
    resources: HashSet<OpId>,
    watches: BTreeMap<OpId, Watch<Encoded>>,
    producers: HashMap<OpId, Producer<ReplicaFrame>>,
    sends: HashSet<OpId>,
    serving: HashSet<OpId>,
}

impl EditorWire {
    /// The wire of an editor whose app is granted `extensions`, of whose published interfaces
    /// this host offers those `offered` says it does (be3:desktop's, where it is a desktop).
    pub fn new(extensions: Vec<String>, offered: fn(&str) -> bool) -> Self {
        Self {
            connection: Connection::new(Side::Host),
            held: None,
            opening: None,
            opens: None,
            taken: 0,
            extensions,
            offered,
            child_statuses: Watch::default(),
            context: Watch::default(),
            events: Events::default(),
            published: HashMap::default(),
            resources: HashSet::default(),
            watches: BTreeMap::new(),
            producers: HashMap::default(),
            sends: HashSet::default(),
            serving: HashSet::default(),
        }
    }

    /// Says what the editor opens as, which the app reads once it holds it.
    pub fn open(&mut self, opening: Opening) {
        if let Some(reply) = self.opens.take() {
            reply.send(&mut self.connection, &opening);
        }
        self.opening = Some(opening);
    }

    /// Ends what the app holds of the editor, which has it hold the editor anew and read what
    /// that opens as, once this is told (`open`). Answers what ended with it.
    pub fn end(&mut self) -> Vec<EditorHeard> {
        self.opening = None;
        self.child_statuses = Watch::default();
        self.context = Watch::default();
        let mut heard = Vec::new();
        if let Some(held) = self.held.take() {
            self.connection
                .complete(held, Outcome::Err(OpError::Canceled));
            while let Some(event) = self.connection.next_event() {
                // What is left are the ends of what was under it, which ask nothing.
                let _ = self.heard(event, &mut heard);
            }
        }
        self.events = Events::default();
        heard
    }

    /// Whether it took the call `op`, or a later one: the app numbers its calls upward.
    pub fn took(&self, op: OpId) -> bool {
        self.taken >= op
    }

    /// Whether `op` is one of its own, which it has yet to complete.
    pub fn serves(&self, op: OpId) -> bool {
        self.connection.is_serving(op)
    }

    pub fn call(&mut self, call: EditorCall) {
        let connection = &mut self.connection;
        match call {
            EditorCall::Watched { open, value } => {
                for (_, watch) in self
                    .published
                    .values_mut()
                    .filter(|(watched, _)| *watched == open)
                {
                    watch.set(connection, value.to_vec());
                }
            }
            EditorCall::ChildStatuses(statuses) => self.child_statuses.change(connection, |held| {
                let mut merged = held.unwrap_or_default();
                for status in statuses {
                    match merged
                        .iter_mut()
                        .find(|held| (held.view, held.child) == (status.view, status.child))
                    {
                        Some(held) => *held = status,
                        None => merged.push(status),
                    }
                }
                merged
            }),
            EditorCall::Context(context) => self.context.change(connection, |_| *context),
        }
    }

    /// Tells the editor what happened around it (`shell.editor-events`).
    pub fn event(&mut self, event: EditorEvent) {
        self.events.push(&mut self.connection, event);
    }

    /// Whether the editor took all that happened around it and waits for more: what is kept
    /// elsewhere until it can hear it (a host channel's news) is taken from there only then.
    pub fn listens(&self) -> bool {
        self.events.waiting(&self.connection)
    }

    /// Answers `op`, which ends it: a watch or a replica is answered only when it is refused.
    pub fn answer(&mut self, op: OpId, outcome: Outcome) {
        self.serving.remove(&op);
        self.sends.remove(&op);
        self.resources.remove(&op);
        self.watches.remove(&op);
        self.connection.complete(op, outcome);
    }

    /// Yields one encoded item on a stream the instance serves, unless it has no credit.
    pub fn stream_item(&mut self, op: OpId, item: &Carried) -> bool {
        self.connection.ready(op) && self.connection.yield_item(op, item).is_ok()
    }

    fn published_watch(&mut self, started: Started, heard: &mut Vec<EditorHeard>) {
        let Some(watching) = crate::published::watching(started.method) else {
            return;
        };
        if let Some(refused) = self.refusal(watching.interface()) {
            self.connection.complete(started.op, Outcome::Err(refused));
            return;
        }
        let mut watch = Watch::default();
        watch.opened(&mut self.connection, started.op);
        self.published.insert(started.op, (watching.id, watch));
        heard.push(EditorHeard::Watch(watching.id, started.op));
    }

    fn refusal(&self, interface: &str) -> Option<OpError> {
        let extension = be_sdk_descriptors::extension_of(interface)?;
        if !self.extensions.iter().any(|granted| granted == extension) {
            return Some(OpError::Denied);
        }
        (!(self.offered)(interface)).then_some(OpError::Unsupported)
    }

    fn published_call(&mut self, started: Started, heard: &mut Vec<EditorHeard>) {
        let refused = match crate::published::interface_of(&started) {
            Some(interface) => self.refusal(interface),
            None => Some(OpError::Unsupported),
        };
        match refused {
            None => heard.push(EditorHeard::Published(started)),
            Some(refused) => self.connection.complete(started.op, Outcome::Err(refused)),
        }
    }

    fn shell(&mut self, call: ShellCall, heard: &mut Vec<EditorHeard>) {
        let connection = &mut self.connection;
        match call {
            ShellCall::Opening { reply } => match &self.opening {
                Some(opening) => reply.send(connection, opening),
                None => self.opens = Some(reply),
            },
            ShellCall::ChildStatuses { stream } => {
                self.child_statuses.opened(connection, stream.op());
            }
            ShellCall::EditorContext { stream } => self.context.opened(connection, stream.op()),
            ShellCall::EditorEvents { stream } => self.events.opened(connection, stream.op()),
            ShellCall::CreationCommitted { reply, created } => {
                reply.send(connection, &());
                self.answered(Ask::Creation, EditorAnswer::Created(created), heard);
            }
            ShellCall::ArtifactRegenerated {
                reply,
                settings,
                outcome,
            } => {
                reply.send(connection, &());
                self.answered(
                    Ask::Artifact(settings),
                    EditorAnswer::Regenerated(outcome),
                    heard,
                );
            }
            // The host that runs the app hears these, on the app's own connection.
            call @ (ShellCall::Tell { .. } | ShellCall::BlockTypes { .. }) => {
                let (op, outcome) = call.refuse(OpError::Unsupported);
                connection.complete(op, outcome);
            }
        }
    }

    /// Takes what the editor answers it was asked, if it was and has yet to.
    fn answered(&mut self, ask: Ask, answer: EditorAnswer, heard: &mut Vec<EditorHeard>) {
        if self.events.answered(&ask) {
            heard.push(EditorHeard::Answer(answer));
        }
    }

    pub fn waiting(&self) -> Vec<OpId> {
        self.watches
            .iter()
            .filter(|(_, watch)| watch.has_room(&self.connection))
            .map(|(op, _)| *op)
            .collect()
    }

    pub fn answer_watch(&mut self, watch: OpId, value: Vec<u8>) {
        if let Some(watch) = self.watches.get_mut(&watch) {
            watch.set(&mut self.connection, value);
        }
    }

    pub fn relay(&mut self, replica: OpId, frame: &ReplicaFrame) -> bool {
        self.producers
            .get(&replica)
            .is_none_or(|producer| producer.send(&mut self.connection, frame).is_ok())
    }

    pub fn accepted(&mut self, send: OpId) {
        if self.sends.remove(&send) {
            self.connection.complete(send, Outcome::returned(&()));
        }
    }

    fn blocks(&mut self, call: blocks::Call, heard: &mut Vec<EditorHeard>) -> Result<(), String> {
        use blocks::Call as Blocks;
        call.validate()
            .map_err(|error| format!("the app asked for something it may not: {error:?}"))?;
        match &call {
            Blocks::ReplicaSend { reply, .. } => {
                self.sends.insert(reply.op());
            }
            Blocks::ReplicaNew { resource, .. } => {
                self.resources.insert(resource.op());
            }
            Blocks::Watch { .. } | Blocks::Search { .. } | Blocks::ShowRequests { .. } => {
                let mut watch = Watch::default();
                watch.opened(&mut self.connection, call.op());
                self.watches.insert(call.op(), watch);
                self.resources.insert(call.op());
            }
            _ => {}
        }
        match call {
            Blocks::ReplicaFrames { this, stream } => {
                self.producers.insert(this.op(), stream);
            }
            call => heard.push(EditorHeard::Blocks(call)),
        }
        Ok(())
    }

    /// Ends `op`, a send, a resource or a wait on one the app gave up. Whether it was one.
    fn ended(&mut self, op: OpId, heard: &mut Vec<EditorHeard>) -> bool {
        let connection = &mut self.connection;
        if self.sends.remove(&op) {
            connection.complete(op, Outcome::Err(OpError::Canceled));
            return true;
        }
        if self.resources.remove(&op) {
            if let Some(producer) = self.producers.remove(&op) {
                producer.fail(connection, OpError::Canceled);
            }
            self.watches.remove(&op);
            connection.complete(op, Outcome::Err(OpError::Canceled));
            heard.push(EditorHeard::Ended(op));
            return true;
        }
        let streamed = self
            .producers
            .iter()
            .find(|(_, producer)| producer.op() == op)
            .map(|(replica, _)| *replica);
        let Some(replica) = streamed else {
            return false;
        };
        self.producers.remove(&replica);
        connection.complete(op, Outcome::Err(OpError::Canceled));
        true
    }

    pub fn take_outbound(&mut self) -> Vec<Vec<u8>> {
        self.connection.take_outbound()
    }

    /// Tells the one published watch `watch` (`EditorHeard::Watch`) `value`, rather than every
    /// watch of its kind the editor holds (`EditorCall::Watched`).
    pub fn set_published(&mut self, watch: OpId, value: Vec<u8>) {
        if let Some((_, watch)) = self.published.get_mut(&watch) {
            watch.set(&mut self.connection, value);
        }
    }

    /// Whether the editor holds a published watch open that `open` opens.
    pub fn watching_published(&self, open: MethodId) -> bool {
        self.published.values().any(|(watched, _)| *watched == open)
    }

    /// Takes a frame the app sent under the editor's grant. The app protocol's interfaces carry
    /// no secret (none takes a `ZeroesOnDrop` argument), so it does not zero it.
    pub fn receive(&mut self, frame: &[u8], heard: &mut Vec<EditorHeard>) -> Result<(), String> {
        self.connection
            .receive(frame)
            .map_err(|error| format!("the app sent a frame that did not decode: {error}"))?;
        while let Some(event) = self.connection.next_event() {
            self.heard(event, heard)?;
        }
        Ok(())
    }

    fn heard(&mut self, event: Incoming, heard: &mut Vec<EditorHeard>) -> Result<(), String> {
        match event {
            Incoming::Started(started) => {
                self.taken = self.taken.max(started.op);
                self.started(started, heard)
            }
            Incoming::Canceled { op } => {
                self.canceled(op, heard);
                Ok(())
            }
            Incoming::Credited { op } => {
                self.asked_for_more(op);
                Ok(())
            }
            Incoming::Completed { .. } | Incoming::Yielded { .. } => Ok(()),
        }
    }

    /// Tells the watch `op`, which took in what it was told before, what came since.
    fn asked_for_more(&mut self, op: OpId) {
        let connection = &mut self.connection;
        if self.child_statuses.is(op) {
            self.child_statuses.tell(connection);
        } else if self.context.is(op) {
            self.context.tell(connection);
        } else if self.events.is(op) {
            self.events.next(connection);
        } else if let Some((_, watch)) = self.published.get_mut(&op) {
            watch.tell(connection);
        } else if let Some(watch) = self.watches.get_mut(&op) {
            watch.tell(connection);
        }
    }

    fn started(&mut self, started: Started, heard: &mut Vec<EditorHeard>) -> Result<(), String> {
        let op = started.op;
        if started.parent.is_none() {
            if !HeldCall::accepts(&started) {
                return Err("the app made a call of an editor under nothing".to_owned());
            }
            if self.held.replace(op).is_some() {
                return Err("the app held an editor it holds already".to_owned());
            }
            return Ok(());
        }
        if crate::published::watching(started.method).is_some() {
            self.published_watch(started, heard);
            return Ok(());
        }
        if crate::published::interface_of(&started).is_some() {
            self.published_call(started, heard);
            return Ok(());
        }
        let connection = &mut self.connection;
        match embed::Call::accept(connection, started) {
            None => {}
            Some(embed::Call::Blocks(call)) => return self.blocks(call, heard),
            Some(embed::Call::HostServices(call)) => {
                match &call {
                    host_services::Call::RevisionPreviewNew { resource, .. } => {
                        self.resources.insert(resource.op())
                    }
                    _ => self.serving.insert(op),
                };
                heard.push(EditorHeard::Service(call));
            }
            // A fetch's `response` and `body` are served as calls of their own, and a cancel of
            // one stops it.
            Some(embed::Call::Network(call)) => {
                match &call {
                    network::Call::FetchNew { resource, .. } => {
                        self.resources.insert(resource.op())
                    }
                    _ => self.serving.insert(op),
                };
                heard.push(EditorHeard::Network(call));
            }
            Some(embed::Call::Debug(
                call @ (DebugCall::Performance { .. } | DebugCall::SimulateAccess { .. }),
            )) => heard.push(EditorHeard::Debug(call)),
            Some(embed::Call::Shell(call)) => self.shell(call, heard),
            Some(_) => connection.complete(op, Outcome::Err(OpError::Unsupported)),
        }
        Ok(())
    }

    fn canceled(&mut self, op: OpId, heard: &mut Vec<EditorHeard>) {
        if self.ended(op, heard) {
            return;
        }
        if self.serving.remove(&op) {
            heard.push(EditorHeard::Withdrawn(op));
        }
        if self.held == Some(op) {
            self.held = None;
        }
        self.child_statuses.closed(op);
        self.context.closed(op);
        if self.events.is(op)
            && let Some(ask) = std::mem::take(&mut self.events).ended()
        {
            heard.push(EditorHeard::Answer(ask.refused()));
        }
        if let Some((open, _)) = self.published.remove(&op)
            && !self.watching_published(open)
        {
            heard.push(EditorHeard::Unwatch(open));
        }
        self.connection
            .complete(op, Outcome::Err(OpError::Canceled));
    }
}

#[cfg(test)]
mod tests;
