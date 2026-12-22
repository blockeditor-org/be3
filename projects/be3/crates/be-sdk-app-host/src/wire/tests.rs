use super::*;
use be_sdk_api::ops::guest::{Executor, Serve, spawn, with_parent};
use be_sdk_api::shell::guest::{self as shell, EditorEventsWatch};
use be_sdk_api::{ChildId, SearchLocation};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

mod a_call_the_app_does_not_wait_on_is_answered_with_the_next_frame_sent;
mod a_frame_sent_to_a_replica_is_answered_once_the_host_takes_it_in;
mod a_replica_relay_waits_for_the_editors_credit_and_drops_nothing;
mod a_watch_of_an_extension_the_manifest_does_not_grant_is_denied;
mod an_artifact_asked_for_again_as_it_is_made_is_answered_once;
mod an_editor_a_roots_host_opened_is_served_by_the_host_through_the_root;
mod an_editor_reads_what_happens_around_it_and_answers_what_it_is_asked;
mod an_editor_that_reads_on_still_answers_what_it_was_asked;
mod closing_an_editor_ends_its_watches;
mod closing_the_last_watch_of_a_kind_unwatches_it;

const INSTANCE: EditorInstanceId = EditorInstanceId(8);
/// An app with one editor open, which asks for what happened around it only when told to.
struct Editing {
    wire: Wire,
    guest: Executor,
    editor: OpId,
    watch: Rc<EditorEventsWatch>,
    took: Rc<RefCell<Vec<Vec<EditorEvent>>>>,
}
impl Editing {
    fn open() -> Self {
        let opened = Rc::new(Cell::new(None));
        let editor = Rc::clone(&opened);
        let guest = Executor::new(Box::new(move |_, started| {
            editor.set(Some(started.op));
            Serve::Resource {
                instance: Rc::new(()),
                on_drop: Box::new(|| Box::pin(async {})),
            }
        }));
        let mut wire = Wire::default();
        wire.open(Opening {
            instance: INSTANCE,
            editor: [1; 16],
            account_id: [4; 16],
            organization_id: [5; 16],
            client_id: [6; 16],
            offers_share: true,
            context: Default::default(),
            kind: be_sdk_api::OpeningKind::Creation(be_sdk_api::OpenCreation {
                template: "canvas".to_owned(),
            }),
        });
        guest
            .step(wire.take_outbound(), &mut Vec::new())
            .expect("the host's frames decode");
        let editor = opened.get().expect("the app served the editor");
        let watch =
            guest.enter(|| Rc::new(with_parent(editor, || EditorEventsWatch::new(INSTANCE))));
        let mut editing = Self {
            wire,
            guest,
            editor,
            watch,
            took: Rc::default(),
        };
        assert!(editing.answers().is_empty());
        editing
    }

    /// Passes frames until none moves: what the wire heard the editor answer.
    fn answers(&mut self) -> Vec<EditorAnswer> {
        let mut heard = Vec::new();
        loop {
            let mut frames = Vec::new();
            self.guest
                .step(self.wire.take_outbound(), &mut frames)
                .expect("the host's frames decode");
            if frames.is_empty() {
                break;
            }
            for frame in frames {
                self.wire
                    .receive(&frame, &mut heard)
                    .expect("the app's frames decode");
            }
        }
        heard
            .into_iter()
            .map(|heard| match heard {
                Heard::Answer(INSTANCE, answer) => answer,
                heard => panic!("only answers are heard, not {heard:?}"),
            })
            .collect()
    }

    fn happens(&mut self, event: EditorEvent) {
        self.wire.event(INSTANCE, event);
    }

    /// The editor asks for what happened next, once.
    fn asks(&mut self) -> Vec<EditorAnswer> {
        let (watch, took) = (Rc::clone(&self.watch), Rc::clone(&self.took));
        self.guest.enter(|| {
            spawn(async move {
                if let Ok(events) = watch.next().await {
                    took.borrow_mut().push(events);
                }
            });
        });
        self.answers()
    }

    fn creates(&mut self, created: Result<[u8; 16], be_sdk_api::Failure>) -> Vec<EditorAnswer> {
        let editor = self.editor;
        self.guest.enter(|| {
            let answered = with_parent(editor, || shell::creation_committed(INSTANCE, created));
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
        let editor = self.editor;
        self.guest.enter(|| {
            let answered = with_parent(editor, || {
                shell::artifact_regenerated(INSTANCE, vec![settings], outcome)
            });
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
