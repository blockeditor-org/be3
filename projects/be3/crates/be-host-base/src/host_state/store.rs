//! The host's own state as the host reads it: a copy held in memory (`Held`), read without a
//! file, and changed by `Write`s that go to it at once and to its keeper (`kept::Keeper`). A
//! native host keeps its keeper here and writes through it as it changes the copy; the web's
//! page hands each write to a worker of the host's own that holds the keeper, so it makes no
//! file call (projects/be3/decisions/web_host_state_in_a_worker.md). Either way there is one copy the host
//! reads and one file it is kept in. The accounts are the block stack's (`be_host_stack::accounts::AccountStore`).

use std::{cell::RefCell, collections::BTreeMap, path::Path};

use super::{
    HostStateError,
    kept::{Keeper, Kept, Write},
};

/// What `host.sqlite3` holds that the host reads: its settings (the apps in use, the display
/// modes tried) and what it keeps for the root (`Kept`).
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct Held {
    pub(super) settings: BTreeMap<String, String>,
    pub(super) kept: BTreeMap<String, Vec<u8>>,
}

impl Held {
    fn apply(&mut self, write: &Write) {
        match write {
            Write::SetSetting(key, value) => {
                self.settings.insert(key.clone(), value.clone());
            }
            Write::Keep(kept, content) => {
                self.kept.insert(kept.name().to_owned(), content.clone());
            }
        }
    }
}

enum Keep {
    Here(Keeper),
    /// Handed to whatever keeps the state elsewhere: the web's host worker.
    Elsewhere(Box<dyn Fn(Write)>),
}

pub struct HostStateStore {
    held: RefCell<Held>,
    keep: Keep,
}

impl HostStateStore {
    /// Opens `host.sqlite3` here, and reads it into the copy the host reads.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, HostStateError> {
        let keeper = Keeper::open(path)?;
        Ok(Self {
            held: RefCell::new(keeper.read()?),
            keep: Keep::Here(keeper),
        })
    }

    /// The state a keeper elsewhere read (`Keeper::read`), each change to which goes to `keep`.
    pub fn kept_elsewhere(held: Held, keep: impl Fn(Write) + 'static) -> Self {
        Self {
            held: RefCell::new(held),
            keep: Keep::Elsewhere(Box::new(keep)),
        }
    }

    pub fn placeholder() -> Self {
        Self {
            held: RefCell::new(Held::default()),
            keep: Keep::Here(Keeper::in_memory()),
        }
    }

    fn write(&self, write: Write) -> Result<(), HostStateError> {
        self.held.borrow_mut().apply(&write);
        match &self.keep {
            Keep::Here(keeper) => keeper.keep(&write),
            Keep::Elsewhere(keep) => {
                keep(write);
                Ok(())
            }
        }
    }

    fn setting(&self, key: &str) -> Option<String> {
        self.held.borrow().settings.get(key).cloned()
    }

    fn set_setting(&self, key: &str, value: &str) -> Result<(), HostStateError> {
        self.write(Write::SetSetting(key.to_owned(), value.to_owned()))
    }

    pub fn warm_apps(&self) -> Result<Vec<String>, HostStateError> {
        Ok(self
            .setting("warm_apps")
            .map(|apps| {
                apps.split('\n')
                    .filter(|app| !app.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default())
    }

    pub fn set_warm_apps(&self, apps: &[String]) -> Result<(), HostStateError> {
        self.set_setting("warm_apps", &apps.join("\n"))
    }

    pub fn kept(&self, kept: Kept) -> Option<Vec<u8>> {
        self.held.borrow().kept.get(kept.name()).cloned()
    }

    pub fn keep(&self, kept: Kept, content: Vec<u8>) -> Result<(), HostStateError> {
        self.write(Write::Keep(kept, content))
    }

    pub fn tried_display_modes(&self) -> Result<Option<String>, HostStateError> {
        Ok(self.setting("tried_display_modes"))
    }

    pub fn set_tried_display_modes(&self, modes: &str) -> Result<(), HostStateError> {
        self.set_setting("tried_display_modes", modes)
    }
}
