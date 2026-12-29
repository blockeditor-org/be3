use be_sdk_api::host_services::guest as host_services;
use be_sdk_api::{AccountStorage, Failure, PushDevice};
use be_sdk_api::{PreferenceSourcesWatch, PushDeviceWatch, StorageUsageWatch};

use crate::{Asked, Editor, HostPreferenceSources, Live};

/// What the settings show of the signed-in account and this device.
#[derive(Clone, Copy)]
pub struct Account(Editor);

impl Account {
    pub fn of(editor: Editor) -> Self {
        Self(editor)
    }

    /// What the server keeps for the account, none until it said, or on a host with no server.
    pub fn storage_usage(&self) -> Live<Option<AccountStorage>> {
        self.0.watched::<StorageUsageWatch>().map(Option::flatten)
    }

    /// Whether this device shows notifications pushed to it, none where it can receive none.
    pub fn push_device(&self) -> Live<Option<PushDevice>> {
        self.0.watched::<PushDeviceWatch>().map(Option::flatten)
    }

    /// Turns pushes to this device on or off; `push_device` follows it. Call it from a
    /// press, since turning them on asks for the person's permission.
    pub fn set_push_device(&self, on: bool) -> Asked<Result<(), Failure>> {
        Asked::of(self.0.host().ask(|| host_services::set_push_device(on)))
    }

    /// The system's and the developer's preference layers.
    pub fn preference_sources(&self) -> Live<HostPreferenceSources> {
        self.0
            .watched::<PreferenceSourcesWatch>()
            .map(Option::unwrap_or_default)
    }
}
