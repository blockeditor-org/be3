//! What the host keeps of an instance apart from its screens and its blocks
//! (`InstanceState`), with no beui, so a forwarded instance is served without them.

use be_lib_geometry::{Rect, Vec2};
use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api::{
    ArtifactDescription, BlockPick, ChildId, ChildStatus, DialogStatus, ViewId, WebViewId,
};
use be_sdk_app_host::calls::Outbound;
use std::collections::BTreeMap;
use uuid::Uuid;

use crate::published::Watched;

/// What the host keeps of an instance apart from its screens and its blocks: whether it opened
/// and what waits for it to, what it was last told, its dialog, artifact and pick, and the
/// interfaces it watches.
#[derive(Default)]
pub struct InstanceState {
    pub artifact: ArtifactState,
    pub dialog: DialogStatus,
    /// The statuses last reported of the children it placed in each view, for an editor a root
    /// guest embeds (`Forwarded`), which has no screen of the host's to keep them.
    pub forwarded_statuses: HashMap<ViewId, HashMap<ChildId, ChildStatus>>,
    pub opened: bool,
    pub deferred: Vec<Outbound>,
    pub reported_focus: Option<Focus>,
    pub reported_editable: Option<bool>,
    /// Whether this device hosts its block, as last told (`editor-event.hosting`).
    pub reported_hosting: Option<be_sdk_api::blocks::HostingHere>,
    /// The layout commits left, after the person picked from its frame menu, in which it may
    /// still open the host's palette (`MENU_PICK_COMMITS` at the pick).
    pub menu_picked: Option<u32>,
    pub picked: Option<BlockPick>,
    /// Whether it asked to be shown as a card (`shell-message.show-card`).
    pub card: bool,
    pub menus: BTreeMap<ViewId, Vec<be_sdk_api::MenuEntry>>,
    /// Whether it said it presents (`shell-message.present`).
    pub presenting: bool,
    /// Whether it shows within an instance that presents, as its placer has it.
    pub presented: bool,
    /// Whether it was last told it is presenting (`editor-event.presenting-changed`).
    pub reported_presenting: bool,
    pub published: Watched,
    pub presence_visible: Option<bool>,
    /// The requests for renders of copied representations still waiting for an answer.
    pub renders: HashSet<u64>,
    pub next_render: u64,
    /// The web views it asked for, which the host cannot show yet (`Serving::drive_web_views`).
    pub unshown_web_views: Vec<WebViewId>,
    /// Where its view is, as the host last placed it (`Serving::set_view`).
    pub view: Option<EditorView>,
    /// The size it was last told it has (`editor-event.resized`).
    pub reported_size: Option<Vec2>,
}

#[derive(Default)]
pub struct ArtifactState {
    pub exporter: String,
    /// Why the instance could not make the artifact again, last it said.
    pub failure: Option<String>,
    pub data: Vec<u8>,
    pub description: Option<ArtifactDescription>,
    pub draft: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Focus {
    pub block: Option<(Uuid, Uuid)>,
    /// The editor the block is shown with when one was asked for by id.
    pub editor: Option<Uuid>,
    pub via: Vec<Uuid>,
}

/// Where an instance's view is, in the host's points, and the scale it is drawn at.
#[derive(Clone, Copy, PartialEq)]
pub struct EditorView {
    pub rect: Rect,
    pub scale: f32,
}
