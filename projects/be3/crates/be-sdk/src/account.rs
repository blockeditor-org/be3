use be_sdk_api::host_services::guest as host_services;
use be_sdk_api::{AccountStorage, DeviceWatch, Failure, StorageUsageWatch};

use crate::{Asked, Editor, HostDevice, Live};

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

    /// Turns pushes to this device on or off; the device's `push` follows it. Call it from a
    /// press, since turning them on asks for the person's permission.
    pub fn set_push_device(&self, on: bool) -> Asked<Result<(), Failure>> {
        Asked::of(self.0.host().ask(|| host_services::set_push_device(on)))
    }

    /// What the host says of the device.
    pub fn device(&self) -> Live<HostDevice> {
        self.0
            .watched::<DeviceWatch>()
            .map(Option::unwrap_or_default)
    }
}
