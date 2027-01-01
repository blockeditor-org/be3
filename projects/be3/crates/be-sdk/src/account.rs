use be_sdk_api::host_services::guest as host_services;
use be_sdk_api::{
    AccountStorage, CameFrom, CameFromWatch, DeviceWatch, Failure, StorageUsageWatch,
};

use crate::{Asked, Editor, HostDevice, KeptStorage, Live};

/// What the host says of the signed-in account and this device.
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

    /// The workspaces that came from accounts kept on a device alone.
    pub fn came_from(&self) -> Live<Vec<CameFrom>> {
        self.0
            .watched::<CameFromWatch>()
            .map(Option::unwrap_or_default)
    }

    /// Turns pushes to this device on or off; the device's `push` follows it. Call it from a
    /// press, since turning them on asks for the person's permission.
    pub fn set_push_device(&self, on: bool) -> Asked<Result<(), Failure>> {
        Asked::of(self.0.host().ask(|| host_services::set_push_device(on)))
    }

    /// Whether what this device holds stays kept, asking a browser that may delete it not to first
    /// if `ask`, which goes in a press, as the browser may ask the person.
    pub fn keep_storage(&self, ask: bool) -> Asked<Result<KeptStorage, Failure>> {
        Asked::of(self.0.host().ask(|| host_services::keep_storage(ask)))
    }

    /// What the host says of the device.
    pub fn device(&self) -> Live<HostDevice> {
        self.0
            .watched::<DeviceWatch>()
            .map(Option::unwrap_or_default)
    }
}
