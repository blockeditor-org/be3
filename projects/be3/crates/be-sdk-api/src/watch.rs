use crate::ops::{Connection, OpError, OpId, Outcome, Reply, wire};

pub struct Watch<T> {
    open: Option<OpId>,
    waiting: Option<OpId>,
    held: Option<T>,
}

pub struct Encoded(pub Vec<u8>);

impl<T> Default for Watch<T> {
    fn default() -> Self {
        Self {
            open: None,
            waiting: None,
            held: None,
        }
    }
}

impl<T> Watch<T> {
    pub fn opened(&mut self, op: OpId) {
        self.open = Some(op);
        self.waiting = None;
    }

    pub fn closed(&mut self, op: OpId) {
        if self.open == Some(op) {
            *self = Self::default();
        }
    }

    pub fn is(&self, op: OpId) -> bool {
        self.open == Some(op)
    }

    pub fn waiting(&self) -> bool {
        self.waiting.is_some()
    }

    pub fn holding(&self) -> bool {
        self.open.is_some() && self.held.is_some()
    }

    pub fn withdraw(&mut self, connection: &mut Connection, next: OpId) -> bool {
        if self.waiting != Some(next) {
            return false;
        }
        self.waiting = None;
        connection.complete(next, Outcome::Err(OpError::Canceled));
        true
    }

    fn wait(&mut self, connection: &mut Connection, next: OpId) {
        if let Some(earlier) = self.waiting.replace(next) {
            connection.complete(earlier, Outcome::Err(OpError::Canceled));
        }
    }

    fn answer(&mut self, connection: &mut Connection, outcome: impl FnOnce(T) -> Outcome) {
        let Some(next) = self.waiting else {
            return;
        };
        if let Some(held) = self.held.take() {
            self.waiting = None;
            connection.complete(next, outcome(held));
        }
    }
}

/// A watched value, answered in be-wasm-schema's format, as its interface's `next` answers.
impl<T: be_wasm_schema::Encode> Watch<T> {
    pub fn change(&mut self, connection: &mut Connection, change: impl FnOnce(Option<T>) -> T) {
        self.held = Some(change(self.held.take()));
        self.answer(connection, |value| {
            Outcome::Ok(wire::encode::<wire::Schema, T>(&value).into())
        });
    }

    pub fn next(&mut self, connection: &mut Connection, reply: Reply<T, wire::Schema>) {
        self.wait(connection, reply.into_op());
        self.answer(connection, |value| {
            Outcome::Ok(wire::encode::<wire::Schema, T>(&value).into())
        });
    }
}

impl Watch<Encoded> {
    pub fn set(&mut self, connection: &mut Connection, value: Vec<u8>) {
        self.held = Some(Encoded(value));
        self.answer(connection, |Encoded(bytes)| Outcome::Ok(bytes.into()));
    }

    pub fn next_encoded(&mut self, connection: &mut Connection, next: OpId) {
        self.wait(connection, next);
        self.answer(connection, |Encoded(bytes)| Outcome::Ok(bytes.into()));
    }

    pub fn end(&mut self, connection: &mut Connection) {
        if let Some(next) = self.waiting.take() {
            connection.complete(next, Outcome::Err(OpError::Canceled));
        }
    }
}

impl crate::shell_types::EditorEvent {
    /// Adds `event` to the `events` an editor has yet to take. Of a kind where only the latest
    /// matters (where a drag is, the child focused, the place revealed, the settings an artifact
    /// is made again with) the one waiting goes, and any other is kept once, at its latest place;
    /// only what a host channel carried, a drop, and a dismissal, each of which ends one more of
    /// what the editor shows, is never replaced. The stack keeps a channel's news back while any
    /// waits here.
    pub fn queue(events: &mut Vec<Self>, event: Self) {
        events.retain(|waiting| match (waiting, &event) {
            (Self::Drag(drag), Self::Drag(_)) => drag.as_ref().is_some_and(|drag| drag.dropped),
            (Self::ChildFocused(_), Self::ChildFocused(_))
            | (Self::Reveal(_), Self::Reveal(_))
            | (Self::RegenerateArtifact(_), Self::RegenerateArtifact(_)) => false,
            (Self::Dismiss | Self::Member(_) | Self::Channel(_), _) => true,
            (waiting, event) => waiting != event,
        });
        events.push(event);
    }
}

impl crate::blocks::ShowRequest {
    pub fn queue(requests: &mut Vec<Self>, request: Self) {
        requests.retain(|waiting| *waiting != request);
        requests.push(request);
    }
}
