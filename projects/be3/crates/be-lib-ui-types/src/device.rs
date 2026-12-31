//! What a host says of the device it runs on, which `be3:root` hands its root with each frame,
//! `be3:stack` its stack, and the app protocol the settings.

use be_wasm_schema::Schema;

use crate::{PreferenceLayer, effect::HostEffects};

/// What the device prefers and can do, as its host says. Until told, it prefers and can nothing.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct HostDevice {
    /// What the platform prefers of how it is drawn, which the person's preferences go over.
    pub system: PreferenceLayer,
    /// What the host's inspector sets over them.
    pub developer: PreferenceLayer,
    /// Whether the host draws effects such as glass under its windows, so that a setting of
    /// theirs does something here.
    pub effects: HostEffects,
    pub push: PushDevice,
}

/// Whether a device shows the notifications pushed to it.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum PushDevice {
    /// Its platform cannot show them.
    #[default]
    Unsupported,
    Off,
    On,
    /// The person refused the permission to show notifications; only the platform's own
    /// settings undo that.
    Denied,
}

/// Whether what a device keeps stays there until the person deletes it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum KeptStorage {
    /// The host keeps it in files of its own.
    InFiles,
    /// It is in a browser's storage, which the browser agreed to keep.
    Kept,
    /// It is in a browser's storage, which the browser may delete when it runs short of space.
    MayGo,
}
