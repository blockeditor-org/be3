use std::sync::Arc;

use be_sdk_api::EditorInstanceId;
use be_sdk_manifest::AppManifest;
use uuid::Uuid;

use be_sdk_app_host::{calls, sent, session, wire};

mod backend;
mod description;
mod docks;
mod fonts;
mod headless;
mod input;
mod instances;
use be_host_blocks::published;
pub use headless::Headless;
mod runtime;
mod surface;
mod wasm;

pub(crate) use runtime::{begin_frame, flush, install_headless, poll, set_focus, settle};
pub use runtime::{close, host};

pub(crate) struct CreationSlot<'a> {
    pub app: &'a AppManifest,
    pub block_types: &'a Arc<crate::AppCatalog>,
    pub client_id: Uuid,
    pub instance: EditorInstanceId,
    pub role: InstanceRole,
}

pub enum CreationState {
    Starting,
    Ready,
    Failed(String),
}

use be_host_blocks::serving::{AppCatalog, EditorBlock, InstanceRole};
