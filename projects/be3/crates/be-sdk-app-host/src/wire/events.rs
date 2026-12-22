//! What happens around one editor, on the watch it reads it from (`editor-events-watch`), and
//! what it was asked there and has yet to answer.

use be_sdk_api::Watch;
use be_sdk_api::ops::{Connection, OpId, Reply, wire};
use be_sdk_api::shell_types::EditorEvent;

use crate::calls::EditorAnswer;

/// What an editor is asked to do as an event of its own, answered with a call (`EditorAnswer`).
#[derive(PartialEq)]
pub(super) enum Ask {
    Creation,
    /// To make its artifact again with these settings.
    Artifact(Vec<u8>),
}

impl Ask {
    fn of(event: &EditorEvent) -> Option<Self> {
        match event {
            EditorEvent::CommitCreation => Some(Self::Creation),
            EditorEvent::RegenerateArtifact(settings) => Some(Self::Artifact(settings.clone())),
            _ => None,
        }
    }

    /// The answer of an editor that ended before it did.
    pub(super) fn refused(self) -> EditorAnswer {
        let failure = be_sdk_api::Failure::Unavailable;
        match self {
            Self::Creation => EditorAnswer::Created(Err(failure)),
            Self::Artifact(_) => EditorAnswer::Regenerated(Err(failure)),
        }
    }
}

/// An editor is only ever asked one of the two: a creation's editor, or an artifact's.
#[derive(Default)]
pub(super) struct Events {
    watch: Watch<Vec<EditorEvent>>,
    /// What it was asked last and has yet to answer: newer settings of an artifact take the
    /// place of older ones, whose answer no longer counts.
    asked: Option<Ask>,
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
        if let Some(ask) = Ask::of(&event) {
            self.asked = Some(ask);
        }
        self.watch.change(connection, |held| {
            let mut events = held.unwrap_or_default();
            EditorEvent::queue(&mut events, event);
            events
        });
    }

    /// The editor asks for what happened next.
    pub(super) fn next(
        &mut self,
        connection: &mut Connection,
        reply: Reply<Vec<EditorEvent>, wire::Schema>,
    ) {
        self.watch.next(connection, reply);
    }

    /// The editor answers `ask`: false when it was not asked it, answered already, or was asked
    /// for something else since.
    pub(super) fn answered(&mut self, ask: &Ask) -> bool {
        self.asked.take_if(|asked| asked == ask).is_some()
    }

    /// Its editor reads it no more: what it was asked and did not answer.
    pub(super) fn ended(self) -> Option<Ask> {
        self.asked
    }
}
