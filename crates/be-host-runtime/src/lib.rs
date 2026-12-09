use std::sync::Arc;

use be_sdk_api::EditorInstanceId;
use be_sdk_manifest::AppManifest;
use uuid::Uuid;

use be_sdk_app_host::{calls, sent, session, wire};

mod audio;
pub use audio::AudioPlayer;
pub(crate) use audio::AudioOutput;
mod backend;
mod description;
mod docks;
mod events;
mod fonts;

pub(crate) use fonts::bundled as bundled_fonts;
mod headless;
mod input;
mod instances;
#[cfg(target_arch = "wasm32")]
mod layers;
pub use headless::{Headless, begin_host_frame};
mod palette;
mod presenter;
mod previews;
mod root;
use be_host_blocks::published;
#[cfg(not(target_arch = "wasm32"))]
pub use root::{RootStart, start_root};
pub use root::{nanos, root_fonts, root_manifest};
mod runtime;
#[cfg(not(target_arch = "wasm32"))]
mod surface;
pub mod thumbnail_pictures;
#[cfg(not(target_arch = "wasm32"))]
mod wasm;
#[cfg(target_arch = "wasm32")]
mod web;

/// Each running wasm guest, apps and type modules alike, by the name its thread has (`app ID` for
/// an app), with the bytes of linear memory it holds.
#[cfg(not(target_arch = "wasm32"))]
pub use be_wasm_host::memories as wasm_memories;
pub use events::{Heard, InstanceEvent, listen};
pub(crate) use input::BlockDrag;
#[cfg(target_arch = "wasm32")]
pub use layers::canvas_style;
pub(crate) use palette::host_draws_palette;
pub use palette::draw_palette;
pub use published::run_as_desktop;
pub use runtime::paste_into;
pub use runtime::{
    app_ids, busy, close, flush, host, install, poll, render_clip, replace_gpu, settle,
    start_frames, take_steps,
};
pub(crate) use runtime::{
    begin_frame, install_headless, set_focus,
};
#[cfg(not(target_arch = "wasm32"))]
pub use wasm::{staged_app, staged_type_modules};
#[cfg(target_arch = "wasm32")]
pub use web::{
    CanvasPlacement, Canvases, DrawsCanvases, offscreen, staged_app, staged_type_modules,
};

pub fn exiting() {
    runtime::exiting();
    #[cfg(not(target_arch = "wasm32"))]
    {
        surface::stop();
        wasm::wait_for_workers(std::time::Duration::from_secs(2));
        be_wasm_host::persist();
    }
}

/// Keeps what V8 optimises of the apps' modules under `directory`, so a later start loads it
/// (be_wasm_host::cache_code_in).
#[cfg(not(target_arch = "wasm32"))]
pub fn cache_code_in(directory: std::path::PathBuf) {
    be_wasm_host::cache_code_in(directory);
}

/// Keeps every app's compiled module for the life of the process (be_wasm_host::keep_compiled).
#[cfg(not(target_arch = "wasm32"))]
pub fn keep_compiled() {
    be_wasm_host::keep_compiled();
}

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

#[derive(Clone, Debug)]
pub(crate) struct PickerRequest {
    pub filter: be_sdk_api::BlockFilter,
    pub parent: be_sdk_api::BlockLocation,
    pub sheet: bool,
}

impl Default for PickerRequest {
    fn default() -> Self {
        Self {
            filter: be_sdk_api::BlockFilter::default(),
            parent: be_sdk_api::BlockLocation::Root,
            sheet: false,
        }
    }
}

thread_local! {
    static PICKERS: std::cell::RefCell<be_lib_stable_hash::HashMap<EditorInstanceId, PickerRequest>> =
        std::cell::RefCell::new(be_lib_stable_hash::HashMap::default());
}

fn picker_request(instance: EditorInstanceId) -> Option<PickerRequest> {
    PICKERS.with(|pickers| pickers.borrow().get(&instance).cloned())
}

thread_local! {
    static EXPORTS: std::cell::RefCell<be_lib_stable_hash::HashMap<EditorInstanceId, be_sdk_api::ExportRequest>> =
        std::cell::RefCell::new(be_lib_stable_hash::HashMap::default());
}

fn export_request(instance: EditorInstanceId) -> Option<be_sdk_api::ExportRequest> {
    EXPORTS.with(|exports| exports.borrow().get(&instance).cloned())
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

