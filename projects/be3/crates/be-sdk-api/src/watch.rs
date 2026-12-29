use crate::ops::{Carried, Connection, OpId};

/// What a host has yet to tell a watch (an `fn` answering `Watch<T>`), which has room for one: what
/// comes while the app is busy is held and changed here, and told once the app asks for more.
pub struct Watch<T> {
    open: Option<OpId>,
    held: Option<T>,
}

/// A value already encoded, which says how secret it is, zeroed when a newer one replaces it before
/// it is read.
pub struct Encoded(Carried);

impl<T> Default for Watch<T> {
    fn default() -> Self {
        Self {
            open: None,
            held: None,
        }
    }
}

/// What a watch holds, as it travels.
pub trait Told {
    fn carried(self) -> Carried;
}

impl<T: be_wasm_schema::Encode> Told for T {
    fn carried(self) -> Carried {
        Carried::of(&self)
    }
}

impl Told for Encoded {
    fn carried(self) -> Carried {
        self.0
    }
}

impl<T: Told> Watch<T> {
    pub fn opened(&mut self, connection: &mut Connection, op: OpId) {
        self.open = Some(op);
        self.tell(connection);
    }

    pub fn closed(&mut self, op: OpId) {
        if self.is(op) {
            *self = Self::default();
        }
    }

    pub fn is(&self, op: OpId) -> bool {
        self.open == Some(op)
    }

    /// Whether the app took in what it was last told, and waits for more.
    pub fn has_room(&self, connection: &Connection) -> bool {
        self.open.is_some_and(|op| connection.ready(op))
    }

    /// Whether there is something it has yet to tell.
    pub fn holding(&self) -> bool {
        self.open.is_some() && self.held.is_some()
    }

    /// Tells what `change` makes of what it has yet to tell, if there is any.
    pub fn change(&mut self, connection: &mut Connection, change: impl FnOnce(Option<T>) -> T) {
        self.hold(change);
        self.tell(connection);
    }

    /// Changes what is to be told without telling it, which `tell` does: what changes several times
    /// at once is told once.
    pub fn hold(&mut self, change: impl FnOnce(Option<T>) -> T) {
        self.held = Some(change(self.held.take()));
    }

    /// Tells what is held, if the app has room for it.
    pub fn tell(&mut self, connection: &mut Connection) {
        if let Some(op) = self.open
            && connection.ready(op)
            && let Some(held) = self.held.take()
        {
            let _ = connection.yield_item(op, &held.carried());
        }
    }
}

impl Watch<Encoded> {
    pub fn set(&mut self, connection: &mut Connection, value: Vec<u8>) {
        self.change(connection, |_| Encoded(Carried::encoded(value)));
    }
}

impl crate::shell_types::EditorEvent {
    /// Adds `event` to the `events` an editor has yet to take. Of a kind where only the latest
    /// matters (the place revealed, the settings an artifact is made again with) the one waiting
    /// goes, and any other is kept once, at its latest place; only what a host channel carried is
    /// never replaced. The stack keeps a channel's news back while any
    /// waits here.
    pub fn queue(events: &mut Vec<Self>, event: Self) {
        events.retain(|waiting| match (waiting, &event) {
            (Self::Reveal(_), Self::Reveal(_))
            | (Self::RegenerateArtifact(_), Self::RegenerateArtifact(_)) => false,
            (Self::Member(_) | Self::Channel(_), _) => true,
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
