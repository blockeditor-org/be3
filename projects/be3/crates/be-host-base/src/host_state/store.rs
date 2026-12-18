//! The host's own state as the host reads it: a copy held in memory (`Held`), read without a
//! file, and changed by `Write`s that go to it at once and to its keeper (`kept::Keeper`). A
//! native host keeps its keeper here and writes through it as it changes the copy; the web's
//! page hands each write to a worker of the host's own that holds the keeper, so it makes no
//! file call (projects/be3/decisions/web_host_state_in_a_worker.md). Either way there is one copy the host
//! reads and one file it is kept in. The accounts are the block stack's (`be_host_stack::accounts::AccountStore`).

use std::{cell::RefCell, collections::BTreeMap, path::Path};

use super::{
    HostStateError,
    kept::{Keeper, Write},
};

/// What `host.sqlite3` holds that the host reads: its settings (the apps in use, the display
/// modes tried) and the input, display and remapper settings.
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct Held {
    pub(super) settings: BTreeMap<String, String>,
    pub(super) input_settings: Option<Vec<u8>>,
    pub(super) display_settings: Option<Vec<u8>>,
    pub(super) remapper: Option<Vec<u8>>,
}

impl Held {
    fn apply(&mut self, write: &Write) {
        match write {
            Write::SetSetting(key, value) => {
                self.settings.insert(key.clone(), value.clone());
            }
            Write::SetInputSettings(content) => self.input_settings = Some(content.clone()),
            Write::SetDisplaySettings(content) => self.display_settings = Some(content.clone()),
            Write::SetRemapper(content) => self.remapper.clone_from(content),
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

    pub fn input_settings(&self) -> Result<Option<Vec<u8>>, HostStateError> {
        Ok(self.held.borrow().input_settings.clone())
    }

    pub fn set_input_settings(&self, content: &[u8]) -> Result<(), HostStateError> {
        self.write(Write::SetInputSettings(content.to_vec()))
    }

    pub fn remapper(&self) -> Result<Option<Vec<u8>>, HostStateError> {
        Ok(self.held.borrow().remapper.clone())
    }

    pub fn set_remapper(&self, content: Option<&[u8]>) -> Result<(), HostStateError> {
        self.write(Write::SetRemapper(content.map(<[u8]>::to_vec)))
    }

    pub fn display_settings(&self) -> Result<Option<Vec<u8>>, HostStateError> {
        Ok(self.held.borrow().display_settings.clone())
    }

    pub fn set_display_settings(&self, content: &[u8]) -> Result<(), HostStateError> {
        self.write(Write::SetDisplaySettings(content.to_vec()))
    }

    pub fn tried_display_modes(&self) -> Result<Option<String>, HostStateError> {
        Ok(self.setting("tried_display_modes"))
    }

    pub fn set_tried_display_modes(&self, modes: &str) -> Result<(), HostStateError> {
        self.set_setting("tried_display_modes", modes)
    }
}
