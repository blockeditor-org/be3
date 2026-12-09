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
pub use headless::Headless;
mod previews;
use be_host_blocks::published;
mod runtime;
#[cfg(not(target_arch = "wasm32"))]
mod surface;
#[cfg(not(target_arch = "wasm32"))]
mod wasm;
#[cfg(target_arch = "wasm32")]
mod web;

pub use runtime::{close, host};
pub(crate) use runtime::{begin_frame, flush, install_headless, poll, set_focus, settle};

#[derive(Clone, Debug, PartialEq)]
pub struct BlockOpen {
    pub id: Uuid,
    pub block_type: Uuid,
    pub via: Option<Uuid>,
    pub editor: Option<Uuid>,
    /// Where in the block to show, which the host hands its editor once it opens.
    pub at: Option<be_sdk_api::SearchLocation>,
}

impl From<BlockOpen> for be_sdk_api::blocks::OpenRequest {
    fn from(open: BlockOpen) -> Self {
        Self {
            block_id: open.id.into_bytes(),
            block_type: open.block_type.into_bytes(),
            via: open.via.map(Uuid::into_bytes),
            editor: open.editor.map(Uuid::into_bytes),
            at: open.at,
        }
    }
}

#[derive(Clone, Debug)]
pub enum EditorAction {
    OpenBlock(BlockOpen),
    Command {
        id: Uuid,
        command: be_sdk_api::BlockCommand,
    },
}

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
