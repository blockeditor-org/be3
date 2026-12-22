//! What happens around one editor, on the watch it reads it from (`editor-events-watch`), and
//! what it was asked there and has yet to answer.

use be_sdk_api::Watch;
use be_sdk_api::ops::{Connection, OpId, Reply, wire};
use be_sdk_api::shell_types::EditorEvent;

use crate::calls::EditorAnswer;

/// What an editor is asked to do as an event of its own, answered with a call (`EditorAnswer`).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Ask {
    Creation,
    Artifact,
}

impl Ask {
    fn of(event: &EditorEvent) -> Option<Self> {
        match event {
            EditorEvent::CommitCreation => Some(Self::Creation),
            EditorEvent::RegenerateArtifact(_) => Some(Self::Artifact),
            _ => None,
        }
    }

    /// The answer of an editor that will not answer it.
    pub(super) fn refused(self) -> EditorAnswer {
        let failure = be_sdk_api::Failure::Unavailable;
        match self {
            Self::Creation => EditorAnswer::Created(Err(failure)),
            Self::Artifact => EditorAnswer::Regenerated(Err(failure)),
        }
    }
}

/// An editor is only ever asked one of the two: a creation's editor, or an artifact's.
#[derive(Default)]
pub(super) struct Events {
    watch: Watch<Vec<EditorEvent>>,
    /// Asked in what the watch holds.
    held: Option<Ask>,
    /// Asked in what the editor took last.
    taken: Option<Ask>,
}

impl Events {
    pub(super) fn opened(&mut self, watch: OpId) {
        self.watch.opened(watch);
    }

    pub(super) fn is(&self, watch: OpId) -> bool {
        self.watch.is(watch)
    }

    /// Whether the editor waits for what happens next, having taken all that did.
    pub(super) fn waiting(&self) -> bool {
        self.watch.waiting()
    }

    pub(super) fn push(&mut self, connection: &mut Connection, event: EditorEvent) {
        let ask = Ask::of(&event);
        let asked = match self.watch.waiting() {
            true => &mut self.taken,
            false => &mut self.held,
        };
        *asked = ask.or(*asked);
        self.watch.change(connection, |held| {
            let mut events = held.unwrap_or_default();
            EditorEvent::queue(&mut events, event);
            events
        });
    }

    /// The editor asks for what happened next: what it was asked before and did not answer, unless
    /// it takes the same ask again now, whose answer stands for both.
    pub(super) fn next(
        &mut self,
        connection: &mut Connection,
        reply: Reply<Vec<EditorEvent>, wire::Schema>,
    ) -> Option<Ask> {
        self.watch.next(connection, reply);
        let asked = self.held.take();
        std::mem::replace(&mut self.taken, asked).filter(|left| asked != Some(*left))
    }

    /// The editor answers `ask`: false when it was not asked it, answered already, or was asked
    /// again since (an artifact's settings changed as it was made), whose answer is still to come.
    pub(super) fn answered(&mut self, ask: Ask) -> bool {
        self.taken.take_if(|taken| *taken == ask).is_some() && self.held != Some(ask)
    }

    /// Its editor reads it no more: what it was asked and did not answer.
    pub(super) fn ended(self) -> Option<Ask> {
        self.taken.or(self.held)
    }
}
