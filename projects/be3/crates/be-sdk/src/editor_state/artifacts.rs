use std::cell::RefCell;
use std::rc::Rc;

use uuid::Uuid;

use crate::state::{Callbacks, Subscription};
use crate::{BlockGraph, EditorHost, OpenArtifact};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Changed {
    Settings,
    Saved,
}

#[derive(Clone)]
pub struct ArtifactsCore(Rc<Inner>);

struct Inner {
    host: EditorHost,
    artifact: OpenArtifact,
    settings: RefCell<Vec<u8>>,
    saved: RefCell<Vec<u8>>,
    // Callbacks keyed by `Changed`, each handed the artifact's new bytes.
    #[allow(clippy::type_complexity)]
    changed: Callbacks<Changed, dyn Fn(&[u8])>,
}

impl ArtifactsCore {
    pub fn new(host: EditorHost, artifact: OpenArtifact) -> Self {
        Self(Rc::new(Inner {
            host,
            artifact,
            settings: RefCell::default(),
            saved: RefCell::default(),
            changed: Callbacks::default(),
        }))
    }

    pub fn settings(&self) -> Vec<u8> {
        self.0.settings.borrow().clone()
    }

    pub fn saved_settings(&self) -> Vec<u8> {
        self.0.saved.borrow().clone()
    }

    pub fn on_settings(&self, run: impl Fn(&[u8]) + 'static) -> Subscription {
        self.0.changed.add(Changed::Settings, Rc::new(run))
    }

    pub fn on_saved_settings(&self, run: impl Fn(&[u8]) + 'static) -> Subscription {
        self.0.changed.add(Changed::Saved, Rc::new(run))
    }

    /// Whether `data` changed what is held.
    fn change(&self, which: Changed, data: &[u8]) -> bool {
        let held = match which {
            Changed::Settings => &self.0.settings,
            Changed::Saved => &self.0.saved,
        };
        if held.borrow().as_slice() == data {
            return false;
        }
        *held.borrow_mut() = data.to_vec();
        for run in self.0.changed.of([&which]) {
            run(data);
        }
        true
    }

    pub fn edit_settings(&self, data: &[u8]) {
        self.change(Changed::Settings, data);
    }

    /// Takes the settings as they are saved: once they changed, they take the place of any edit.
    pub fn receive_settings(&self, saved: &[u8]) {
        if self.change(Changed::Saved, saved) {
            self.change(Changed::Settings, saved);
        }
    }

    /// Closes the settings dialog, saving the settings as they were edited.
    pub fn apply_settings(&self) {
        self.0.host.apply_settings(self.settings());
    }

    pub fn host(&self) -> &EditorHost {
        &self.0.host
    }

    pub fn graph(&self) -> BlockGraph {
        self.0.host.graph()
    }

    pub fn block_id(&self) -> Uuid {
        self.0.artifact.block_id
    }

    pub fn block_type(&self) -> Uuid {
        self.0.artifact.block_type
    }

    pub fn source(&self) -> Uuid {
        self.0.artifact.source
    }

    pub fn artifact(&self) -> &OpenArtifact {
        &self.0.artifact
    }

    /// The exporter of the source's editor that makes the artifact.
    pub fn exporter(&self) -> &str {
        &self.0.artifact.exporter
    }
}
