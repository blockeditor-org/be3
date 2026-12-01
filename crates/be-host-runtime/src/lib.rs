use std::sync::Arc;

use be_sdk_api::{
    ChildId, ChildLayer, ChildMode, EditorCapabilities, EditorInstanceId, InteractionMode,
    ResizeMode, ScreenId, ViewId,
};
use be_sdk_manifest::AppManifest;
use beui::{Rect, Vec2};
use uuid::Uuid;

use be_sdk_app_host::{calls, sent, session, wire};

mod audio;
pub use audio::{AudioOutput, AudioPlayer};
mod backend;
mod description;
mod docks;
mod events;
mod fonts;
mod forwarded;
pub use forwarded::Forwarded;

pub use fonts::bundled as bundled_fonts;
mod headless;
use be_host_blocks::heads;
mod input;
mod instances;
mod layers;
use be_host_blocks::members;
pub use headless::{Headless, begin_host_frame};
mod palette;
mod pieces;
mod presenter;
mod previews;
use be_host_blocks::published;
mod runtime;
#[cfg(not(target_arch = "wasm32"))]
mod surface;
#[cfg(not(target_arch = "wasm32"))]
mod wasm;
#[cfg(target_arch = "wasm32")]
mod web;
mod windows;

/// Each running wasm guest, apps and type modules alike, by the name its thread has (`app ID` for
/// an app), with the bytes of linear memory it holds.
#[cfg(not(target_arch = "wasm32"))]
pub use be_wasm_host::memories as wasm_memories;
pub use description::describe;
pub use events::{Heard, InstanceEvent, listen};
pub use input::{BlockDrag, read_dropped};
pub use instances::{EditorView, Focus, roles_revision, set_hosting};
#[cfg(target_arch = "wasm32")]
pub use layers::canvas_style;
pub(crate) use palette::host_draws_palette;
pub use palette::{PaletteAsk, draw_palette, instance_actions, run_view_action, take_palette_asks};
pub use pieces::uncovered as uncovered_pieces;
pub use presenter::Piece;
pub use presenter::Pieces;
#[cfg(target_arch = "wasm32")]
pub use presenter::shown as shown_blits;
pub use presenter::{AnchoredBlits, Blit};
pub use published::run_as_desktop;
#[cfg(target_arch = "wasm32")]
pub use runtime::place_screens;
pub use runtime::{
    PlacedView, ViewPlace, ViewPlacer, ViewSlot, anchored_blits, anchored_drawing, back_view,
    dismiss_anchored_views, drag_over_view, forward_anchored, forward_view, frames, intercept_tap,
    intercept_view, mount_view, place_view, placed_view, pressed_outside_view, set_view_inert,
    take_changed, unmount_view, unplace_view, view_damage, view_drawing, view_has_keyboard,
    view_placed, view_published,
};
pub use runtime::{
    app_ids, artifact, artifact_draft, artifact_failure, assigned_size, begin_frame, busy, card,
    close, commit_creation, content_moved, content_view, crash, creation, dialog_status, dismiss,
    docked_placer, drawing, editing_and_hosting, flush, forget_dialog_answer, frame_child,
    frame_rects, hold, host, in_use, install, install_headless, intrinsic_size, kill, menu,
    menu_pick, pass_child_focus, picked, poll, present, presenting, preview_image, record_pacing,
    regenerate_artifact, render_clip, replace_gpu, report_child_details, report_child_focus,
    report_children, reported_a_frame, request_painting, resized, restart_app, reveal,
    revoke_frame_child, running, set_artifact_states, set_focus, set_presence_visible,
    set_presented, set_shell, settle, show_block, show_dialog, show_history, show_panel,
    start_frames, take_steps, take_stopped, view_placement_of, view_size, warm,
};
#[cfg(not(target_arch = "wasm32"))]
pub use wasm::{staged_app, staged_worker};
#[cfg(target_arch = "wasm32")]
pub use web::{CanvasPlacement, Canvases, DrawsCanvases, staged_app};
pub use windows::{forget_windows, request_windows, take_window_requests};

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
/// (be_wasm_host::cache_code_in). `BE3_CODE_CACHE` names another directory instead, which
/// `BE3_CODE_CACHE_READ_ONLY` only reads: a host test's, which its build made by running its host
/// (crates/be-host-tests/apps.bzl).
#[cfg(not(target_arch = "wasm32"))]
pub fn cache_code_in(directory: std::path::PathBuf) {
    match std::env::var_os("BE3_CODE_CACHE") {
        Some(given) => be_wasm_host::cache_code_in(
            given.into(),
            std::env::var_os("BE3_CODE_CACHE_READ_ONLY").is_none(),
        ),
        None => be_wasm_host::cache_code_in(directory, true),
    }
}

pub const MAX_LIVE_CHILDREN: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub struct BlockOpen {
    pub id: Uuid,
    pub block_type: Uuid,
    pub via: Option<Uuid>,
    pub editor: Option<Uuid>,
    /// Where in the block to show, which the host hands its editor once it opens.
    pub at: Option<be_sdk_api::SearchLocation>,
}

#[derive(Clone, Debug)]
pub enum EditorAction {
    OpenBlock(BlockOpen),
    Command {
        id: Uuid,
        command: be_sdk_api::BlockCommand,
    },
    SimulateAccess {
        id: Uuid,
        access: be_sdk_api::AccessLevel,
    },
}

#[derive(Clone, Debug, Default)]
pub struct AppCatalog {
    pub catalog: be_sdk_api::Catalog,
    pub debug_templates: Vec<be_sdk_api::DebugTemplate>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HostChild {
    pub child: ChildId,
    pub frame_owner: bool,
    pub own_frame: bool,
    /// Whether it takes its placer's frame over, as `Instances::framing` says: the first active
    /// or live block placed without a frame of its own in its placer's content view, which has a
    /// frame, not taken back and with a positive rect (guides/apps/children.md, A child that
    /// takes the frame).
    pub takes_frame: bool,
    pub top_bar: be_sdk_api::TopBar,
    pub content: HostContent,
    pub rect: Rect,
    pub view_rect: Rect,
    pub occluders: Vec<Rect>,
    pub clip: Rect,
    pub layer: ChildLayer,
    pub mode: ChildMode,
    pub intrinsic: Option<Vec2>,
    pub fit: Option<Vec2>,
    pub rotation: f32,
    pub opacity: f32,
    pub corner_radius: f32,
    pub dialog: Option<be_sdk_api::DialogFrame>,
    pub anchored: Option<be_sdk_api::ViewId>,
    pub keyboard: bool,
    pub sheet: bool,
    pub anchor: Option<Rect>,
    pub fullscreen: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HostAnchored {
    pub id: be_sdk_api::ViewId,
    pub parent: Option<be_sdk_api::ViewId>,
    pub opened: u64,
    pub screen: be_sdk_api::ScreenId,
    pub rect: Rect,
    pub bounds: Rect,
    pub painted: Vec<Rect>,
    pub floating: Vec<Rect>,
    pub scrims: Vec<beui::layer::Scrim>,
    pub surface: u32,
    pub pixels_per_point: f32,
    pub dismiss_on_outside_press: bool,
    pub trigger: Option<Rect>,
    pub keyboard: bool,
    pub blocks_owner: bool,
    pub edge: bool,
}

impl HostAnchored {
    pub fn takes(&self, pos: beui::Pos2) -> bool {
        self.floating.iter().any(|rect| rect.contains(pos))
    }

    /// How it hangs, as the dismissal every host shares reads it.
    pub fn hung(&self) -> be_sdk_app_host::anchored::Hung {
        be_sdk_app_host::anchored::Hung {
            id: self.id,
            parent: self.parent,
            floating: self.floating.clone(),
            dismiss_on_outside_press: self.dismiss_on_outside_press,
            trigger: self.trigger,
            blocks_owner: self.blocks_owner,
        }
    }
}

/// What a press at `pos` closes of `layers`, one owner's in the order they opened
/// (be-sdk-app-host's `anchored::dismissed_by_press`).
pub fn dismissed_by_press(layers: &[HostAnchored], pos: beui::Pos2) -> Vec<be_sdk_api::ViewId> {
    let hung: Vec<_> = layers.iter().map(HostAnchored::hung).collect();
    be_sdk_app_host::anchored::dismissed_by_press(&hung, pos)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum HostContent {
    Block {
        block_id: Uuid,
        block_type: Uuid,
        view_block: Option<Uuid>,
        editor: Option<Uuid>,
    },
    Panel(be_sdk_api::HostPanel),
    Window(be_sdk_api::HostWindowId),
    Creation {
        editor: Uuid,
        template: String,
    },
    ArtifactSettings(Uuid),
    DockTab {
        block: Uuid,
        tab: u64,
    },
    Picker {
        filter: be_sdk_api::BlockFilter,
        parent: be_sdk_api::BlockLocation,
    },
    Rename(Uuid),
    /// The Export dialog of a block, run in the app of the block's editor.
    Export {
        block: Uuid,
        request: be_sdk_api::ExportRequest,
    },
}

impl HostContent {
    pub fn block_id(&self) -> Option<Uuid> {
        match self {
            Self::Block { block_id, .. } => Some(*block_id),
            Self::Panel(_)
            | Self::Window(_)
            | Self::Creation { .. }
            | Self::ArtifactSettings(_)
            | Self::DockTab { .. }
            | Self::Picker { .. }
            | Self::Rename(_)
            | Self::Export { .. } => None,
        }
    }

    pub fn editor(&self) -> Option<Uuid> {
        match self {
            Self::Block { editor, .. } => *editor,
            Self::Panel(_)
            | Self::Window(_)
            | Self::Creation { .. }
            | Self::ArtifactSettings(_)
            | Self::DockTab { .. }
            | Self::Picker { .. }
            | Self::Rename(_)
            | Self::Export { .. } => None,
        }
    }
}

impl HostChild {
    pub fn block_id(&self) -> Option<Uuid> {
        self.content.block_id()
    }

    pub fn is_below(&self) -> bool {
        matches!(self.layer, ChildLayer::Below)
    }

    /// Whether it composites over its placer's own pixels, which then cannot draw over it: placed
    /// `Above`, or taking its placer's frame. Every other child, active or live ones included,
    /// lies under them, so what its placer draws after it (a drag's ghost, a drop's highlight)
    /// covers it (guides/apps/children.md, Drawing order).
    pub fn is_over_placer(&self) -> bool {
        !self.is_below() || self.takes_frame
    }

    pub fn is_active(&self) -> bool {
        matches!(
            self.mode,
            ChildMode::Active | ChildMode::Live | ChildMode::InPlace
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HostChildStatus {
    pub child: ChildId,
    pub available: bool,
    pub intrinsic: Option<Vec2>,
    pub active: bool,
    pub interaction: InteractionMode,
    pub capabilities: EditorCapabilities,
    pub resize: ResizeMode,
    pub error: Option<String>,
    pub menu: Vec<be_sdk_api::MenuEntry>,
    pub creation: Option<be_sdk_api::CreationProgress>,
    pub preview: be_sdk_api::ChildPreview,
    pub dialog: be_sdk_api::DialogStatus,
    pub picked: Option<be_sdk_api::BlockPick>,
    pub card: bool,
    pub title: Option<String>,
    pub icon: Option<be_sdk_api::Picture>,
    pub group: Option<String>,
    pub raised: u64,
    pub rung: u64,
    pub minimized: u64,
    pub fullscreen: bool,
    pub notice: Option<String>,
    pub menu_asked: Option<be_sdk_api::MenuAsk>,
}

#[derive(Clone, Debug)]
pub struct ChildCommit {
    pub child: ChildId,
    /// Resolved when the block is made (`app_graph::parent_of`), so a commit to Unfiled waits
    /// until the account's Unfiled exists.
    pub parent: be_sdk_api::BlockLocation,
    pub name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PickerRequest {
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

pub fn ask_picker(instance: EditorInstanceId, request: PickerRequest) {
    PICKERS.with(|pickers| pickers.borrow_mut().insert(instance, request));
}

pub fn forget_picker(instance: EditorInstanceId) {
    PICKERS.with(|pickers| pickers.borrow_mut().remove(&instance));
}

fn picker_request(instance: EditorInstanceId) -> Option<PickerRequest> {
    PICKERS.with(|pickers| pickers.borrow().get(&instance).cloned())
}

thread_local! {
    static EXPORTS: std::cell::RefCell<be_lib_stable_hash::HashMap<EditorInstanceId, be_sdk_api::ExportRequest>> =
        std::cell::RefCell::new(be_lib_stable_hash::HashMap::default());
}

/// What the Export dialog `instance` opens as (`InstanceRole::Export`) runs: which exporter, and
/// the settings it starts from.
pub fn ask_export(instance: EditorInstanceId, request: be_sdk_api::ExportRequest) {
    EXPORTS.with(|exports| exports.borrow_mut().insert(instance, request));
}

pub fn forget_export(instance: EditorInstanceId) {
    EXPORTS.with(|exports| exports.borrow_mut().remove(&instance));
}

fn export_request(instance: EditorInstanceId) -> Option<be_sdk_api::ExportRequest> {
    EXPORTS.with(|exports| exports.borrow().get(&instance).cloned())
}

pub struct RuntimeStatus {
    pub app_id: String,
    pub state: String,
    pub surface: SurfaceStatus,
    pub steps: u64,
    pub frames: u64,
    pub uptime: Option<std::time::Duration>,
    pub instances: Vec<InstanceStatus>,
}

pub struct SurfaceStatus {
    pub index: u32,
    pub serial: u64,
    pub pixels: u64,
    pub placements: usize,
}

pub struct InstanceStatus {
    pub instance: EditorInstanceId,
    pub block: Option<Uuid>,
    pub role: &'static str,
    pub opened: bool,
    pub intrinsic: Option<Vec2>,
    pub view: Option<Rect>,
    pub artifact: Option<ArtifactStatus>,
    pub screens: Vec<ScreenStatus>,
}

pub struct ArtifactStatus {
    pub data: usize,
    pub draft: Option<usize>,
    pub description: Option<String>,
}

pub struct ScreenStatus {
    pub screen: ScreenId,
    pub view: ViewId,
    pub logical: Vec2,
    pub pixels: [u32; 2],
    pub scale_factor: f32,
    pub raster: f32,
    pub used: Option<Vec2>,
    pub placement: Option<[u32; 3]>,
    pub drawn: bool,
    pub children: usize,
    pub serial: u64,
}

pub fn preview_scale(size: Vec2, scale_factor: f32) -> f32 {
    const MAXIMUM: f32 = 2048.0;
    let scale = scale_factor.max(f32::EPSILON);
    let largest = size.x.max(size.y) * scale;
    match largest > MAXIMUM {
        true => MAXIMUM / largest * scale,
        false => scale,
    }
}

pub struct CreationSlot<'a> {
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

#[derive(Clone, Copy)]
pub struct EditorBlock {
    pub id: Uuid,
    pub block_type: Uuid,
    pub view_block: Option<Uuid>,
}

#[derive(Clone, Copy)]
pub enum InstanceRole {
    Editor(Uuid, EditorBlock),
    Creation(Uuid, &'static str),
    Artifact(Uuid, EditorBlock, Uuid),
    Picker(Uuid),
    Rename(Uuid, Uuid, bool),
    /// The Export dialog of a block (`ask_export` says what it runs), in the app of the
    /// block's editor.
    Export(Uuid, EditorBlock),
    /// A host component (the manifest's `hosts`) on a block: no frame, no view, no input
    /// (guides/apps/host_services.md, "Host components").
    Host(Uuid, EditorBlock),
}

impl InstanceRole {
    pub fn block(self) -> Option<EditorBlock> {
        match self {
            Self::Editor(_, block) | Self::Artifact(_, block, _) | Self::Host(_, block) => {
                Some(block)
            }
            Self::Creation(..) | Self::Picker(..) | Self::Rename(..) | Self::Export(..) => None,
        }
    }
}

pub struct ArtifactSlot<'a> {
    pub app: &'a AppManifest,
    pub block_types: &'a Arc<crate::AppCatalog>,
    pub client_id: Uuid,
    pub instance: EditorInstanceId,
    pub editor: Uuid,
    pub block: EditorBlock,
    pub source: Uuid,
    pub exporter: &'a str,
    pub data: &'a [u8],
    pub resync: bool,
}

pub enum ArtifactState {
    Starting,
    Described(String),
    Failed(String),
}
