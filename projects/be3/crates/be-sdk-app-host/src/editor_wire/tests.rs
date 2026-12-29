use super::*;
use be_sdk_api::blocks::ChannelEvent;
use be_sdk_api::ops::guest::{Executor, Stream, spawn, with_parent};
use be_sdk_api::shell::guest as shell;
use be_sdk_api::{EditorInstanceId, SearchLocation};
use be_wasm_sandbox_api::held::guest::Held;
use std::cell::RefCell;
use std::pin::pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use uuid::Uuid;

mod a_frame_sent_to_a_replica_is_answered_once_the_host_takes_it_in;
mod a_replica_relay_waits_for_the_editors_credit_and_drops_nothing;
mod a_refused_watch_is_kept_no_longer;
mod a_watch_of_an_extension_the_manifest_does_not_grant_is_denied;
mod an_artifact_asked_for_again_as_it_is_made_is_answered_once;
mod an_editor_opened_anew_ends_what_was_held_of_it;
mod an_editor_reads_what_happens_around_it_and_answers_what_it_is_asked;
mod an_editor_that_reads_on_still_answers_what_it_was_asked;
mod closing_an_editor_ends_its_watches;
mod closing_the_last_watch_of_a_kind_unwatches_it;

const INSTANCE: EditorInstanceId = EditorInstanceId(8);

/// An app that holds one editor, and the wire of what serves it.
struct Holding {
    wire: EditorWire,
    guest: Executor,
    held: Option<Held>,
    heard: Vec<EditorHeard>,
}

impl Holding {
    fn granted(extensions: &[&str], offered: fn(&str) -> bool) -> Self {
        let extensions = extensions.iter().map(|&name| name.to_owned()).collect();
        let guest = Executor::new(Box::new(|_, _| {
            panic!("what serves an editor asks nothing")
        }));
        let held = guest.enter(|| Held::new("editor".to_owned()));
        let mut holding = Self {
            wire: EditorWire::new(extensions, offered),
            guest,
            held: Some(held),
            heard: Vec::new(),
        };
        holding.exchange();
        holding
    }

    fn new() -> Self {
        Self::granted(&[], |_| false)
    }

    /// Runs `run` in the app, its calls under the editor.
    fn under<R>(&self, run: impl FnOnce() -> R) -> R {
        let held = self.held.as_ref().expect("the app holds the editor").op();
        self.guest.enter(|| with_parent(held, run))
    }

    /// Passes frames until none moves.
    fn exchange(&mut self) {
        loop {
            let mut frames = Vec::new();
            self.guest
                .step(self.wire.take_outbound(), &mut frames)
                .expect("the host's frames decode");
            if frames.is_empty() {
                return;
            }
            for frame in frames {
                self.wire
                    .receive(&frame, &mut self.heard)
                    .expect("the app's frames decode");
            }
        }
    }
}

/// Whether a watch was told more, or why it ended.
async fn next<T: for<'any> be_wasm_schema::Decode<'any>>(
    watch: &mut Stream<T>,
) -> Result<(), OpError> {
    match watch.recv().await {
        Some(_) => Ok(()),
        None => Err(watch.failed().expect("a watch never finishes")),
    }
}

fn opening() -> Opening {
    Opening {
        instance: INSTANCE,
        editor: Uuid::from_bytes([1; 16]),
        account_id: Uuid::from_bytes([4; 16]),
        organization_id: Uuid::from_bytes([5; 16]),
        client_id: Uuid::from_bytes([6; 16]),
        settings: Vec::new(),
        offers_share: true,
        context: Default::default(),
        kind: be_sdk_api::OpeningKind::Creation(be_sdk_api::OpenCreation {
            template: "canvas".to_owned(),
        }),
    }
}

/// An app with one editor open, which asks for what happened around it only when told to.
struct Editing {
    holding: Holding,
    watch: Option<Stream<Vec<EditorEvent>>>,
    /// Whether it asks for what happened next, and has yet to be told.
    asking: bool,
    took: Vec<Vec<EditorEvent>>,
}

impl Editing {
    fn open() -> Self {
        let holding = Holding::new();
        let watch = holding.under(shell::editor_events);
        let mut editing = Self {
            holding,
            watch: Some(watch),
            asking: false,
            took: Vec::new(),
        };
        assert!(editing.answers().is_empty());
        editing
    }

    /// Passes frames until none moves: what the wire heard the editor answer.
    fn answers(&mut self) -> Vec<EditorAnswer> {
        self.takes();
        self.holding.exchange();
        self.takes();
        std::mem::take(&mut self.holding.heard)
            .into_iter()
            .map(|heard| match heard {
                EditorHeard::Answer(answer) => answer,
                heard => panic!("only answers are heard, not {heard:?}"),
            })
            .collect()
    }

    fn happens(&mut self, event: EditorEvent) {
        self.holding.wire.event(event);
    }

    /// The editor asks for what happened next, once.
    fn asks(&mut self) -> Vec<EditorAnswer> {
        self.asking = true;
        self.answers()
    }

    fn takes(&mut self) {
        if self.asking
            && let Some(watch) = &mut self.watch
            && let Poll::Ready(Some(events)) =
                pin!(watch.recv()).poll(&mut Context::from_waker(Waker::noop()))
        {
            self.asking = false;
            self.took.push(events);
        }
    }

    fn creates(&mut self, created: Result<Uuid, be_sdk_api::Failure>) -> Vec<EditorAnswer> {
        self.holding.under(|| {
            let answered = shell::creation_committed(created);
            spawn(async move {
                answered.await.expect("the host takes every answer");
            });
        });
        self.answers()
    }

    /// The editor answers that it made its artifact with `settings`.
    fn regenerates(
        &mut self,
        settings: u8,
        outcome: Result<(), be_sdk_api::Failure>,
    ) -> Vec<EditorAnswer> {
        self.holding.under(|| {
            let answered = shell::artifact_regenerated(vec![settings], outcome);
            spawn(async move {
                answered.await.expect("the host takes every answer");
            });
        });
        self.answers()
    }
}

fn reveal(place: &str) -> EditorEvent {
    EditorEvent::Reveal(SearchLocation {
        key: place.to_owned(),
        text: String::new(),
    })
}
