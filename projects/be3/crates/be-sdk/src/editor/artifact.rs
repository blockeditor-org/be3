use std::cell::{Cell, RefCell};
use std::rc::Rc;

use be_sdk_api::{ArtifactDescription, Failure, ops::guest::Sender};
use uuid::Uuid;

use super::Editor;
use crate::OpenArtifact;
use crate::live::{Live, Subject};
use crate::surface::toolkit;

type Describe = Rc<dyn Fn(&[u8]) -> Result<String, String>>;
type Remake = Rc<dyn Fn(Regenerate)>;

/// A block an exporter makes of another, opened to keep it made or to choose its settings.
#[derive(Clone)]
pub struct Artifact(Rc<Inner>);

struct Inner {
    editor: Editor,
    open: OpenArtifact,
    settings: Rc<RefCell<Vec<u8>>>,
    saved: Rc<RefCell<Vec<u8>>>,
    describe: RefCell<Option<Describe>>,
    regenerate: RefCell<Option<Remake>>,
}

/// The host asks to have an artifact made again from `settings`, and hears how that went. Dropped
/// unanswered, as once newer settings take its place, it is asked no longer.
pub struct Regenerate {
    pub settings: Vec<u8>,
    asked: Sender<Result<(), Failure>>,
}

impl Regenerate {
    pub fn answer(self, made: Result<(), String>) {
        self.asked.send(made.map_err(Failure::Failed));
    }
}

impl Artifact {
    /// The artifact `open` names, whose settings are stored as `saved`.
    pub(crate) fn new(editor: Editor, open: OpenArtifact, saved: Vec<u8>) -> Self {
        Self(Rc::new(Inner {
            editor,
            open,
            settings: Rc::new(RefCell::new(saved.clone())),
            saved: Rc::new(RefCell::new(saved)),
            describe: RefCell::default(),
            regenerate: RefCell::default(),
        }))
    }

    /// The editor that reads its source.
    pub fn editor(&self) -> Editor {
        self.0.editor
    }

    pub fn block_id(&self) -> Uuid {
        self.0.open.block_id
    }

    /// The exporter of the source's editor that makes it.
    pub fn exporter(&self) -> &str {
        &self.0.open.exporter
    }

    /// Its settings as they are being edited: once those stored change, they take the place of any
    /// edit.
    pub fn settings(&self) -> Live<Vec<u8>> {
        self.live(Subject::Settings, &self.0.settings)
    }

    pub fn saved_settings(&self) -> Live<Vec<u8>> {
        self.live(Subject::SavedSettings, &self.0.saved)
    }

    fn live(&self, subject: Subject, held: &Rc<RefCell<Vec<u8>>>) -> Live<Vec<u8>> {
        let held = Rc::clone(held);
        Live::new(self.0.editor.host().told(), subject, move || {
            held.borrow().clone()
        })
    }

    pub fn set_settings(&self, settings: Vec<u8>) {
        if self.0.settings.replace(settings.clone()) != settings {
            self.0.editor.host().told().changed(Subject::Settings);
        }
    }

    /// Closes the settings dialog, storing the settings as they were edited.
    pub fn apply_settings(&self) {
        let settings = self.0.settings.borrow().clone();
        self.0.editor.host().apply_settings(settings);
    }

    /// Says in a line what the stored settings make, as `describe` does, or why they cannot be read.
    pub fn on_describe(&self, describe: impl Fn(&[u8]) -> Result<String, String> + 'static) {
        *self.0.describe.borrow_mut() = Some(Rc::new(describe));
    }

    /// Makes it again when the host asks. `run` is kept for as long as this is, so it holds none of
    /// it.
    pub fn on_regenerate(&self, run: impl Fn(Regenerate) + 'static) {
        let scope = (toolkit().scope)();
        let run = move |asked: Regenerate| {
            let asked = Cell::new(Some(asked));
            scope(&|| asked.take().into_iter().for_each(&run));
        };
        *self.0.regenerate.borrow_mut() = Some(Rc::new(run));
    }

    /// Says why it could not be made again as its source last changed, or none once it was,
    /// whether or not the host asked for it.
    pub fn fail(&self, failure: Option<String>) {
        let host = self.0.editor.host();
        host.say(|said| said.artifact_failure = failure);
    }

    /// Takes the settings as they are stored now.
    pub(crate) fn receive(&self, saved: Vec<u8>) {
        if self.0.saved.replace(saved.clone()) != saved {
            self.0.editor.host().told().changed(Subject::SavedSettings);
            self.set_settings(saved);
            self.describe();
        }
    }

    pub(crate) fn describe(&self) {
        let describe = self.0.describe.borrow().clone();
        let described = match describe {
            Some(describe) => describe(&self.0.saved.borrow()),
            None => Err("this editor does not generate artifacts".to_owned()),
        };
        let described = match described {
            Ok(summary) => ArtifactDescription::Described(summary),
            Err(error) => ArtifactDescription::Unreadable(error),
        };
        let host = self.0.editor.host();
        host.say(|said| said.artifact = Some(described));
    }

    pub(crate) fn regenerate(&self, settings: Vec<u8>, asked: Sender<Result<(), Failure>>) {
        let run = self.0.regenerate.borrow().clone();
        if let Some(run) = run {
            run(Regenerate { settings, asked });
        }
    }
}
