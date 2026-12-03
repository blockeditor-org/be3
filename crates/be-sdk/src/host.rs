use be_lib_stable_hash::{HashMap, HashSet};
use std::{
    any::{Any, TypeId},
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use crate::asked::{Asked, Task, asking};
use crate::graph::BlockParent;
use crate::network::{Request, Response};
use crate::state::Subscription;
use be_lib_geometry::{Pos2, Rect, Vec2};
use be_sdk_api::OfferedClipItem;
use be_sdk_api::TopBar;
use be_sdk_api::host_services::guest as host_services;
use be_sdk_api::network::guest as network;
use be_sdk_api::ops::OpError;
use be_sdk_api::shell_types::{ChildCreation, ChildMenuChoice, ClipOffer, DragStart, ShellMessage};
use be_sdk_api::{
    AccessLevel, AccessListing, ArtifactAction, AudioCommand, AudioSource, AudioStatus, BlockAgent,
    BlockCommand, BlockPick, ChildContent, ChildId, ChildLayer, ChildMode, ChildPlacement,
    ChildStatus, DialogAnswer, DialogFrame, EditorInstanceId, Failure, FilePick, FileSave, FitArea,
    HostPanel, HostView, HostWindowId, LinkAdmits, MenuEntry, NotifyMode, Occluder, ParentView,
    PerformanceMeasurement, RevisionsPage, ShareLink, ShellDialog, TerminalHostBe, ViewChange,
    ViewId, ViewPlacement, Watched, WebViewCommand, WebViewEvent, WebViewId,
};
pub use be_sdk_api::{BlockFilter, FileFilter, SavedFile};
use be_sdk_type_guest::editor::{EditorOperation, FromEditor, Snapshot, ToEditor};
use be_sdk_ui::BlockCatalog;
use uuid::Uuid;

#[derive(Clone, Copy)]
pub struct BlockDrag {
    pub position: Pos2,
    pub block_id: Uuid,
    pub block_type: Uuid,
    pub dropped: bool,
    /// Whether the drop moves the block here, copies it, or adds a reference.
    pub action: be_sdk_api::DropAction,
}

#[derive(Clone)]
pub struct HostContent {
    pub content_type: Uuid,
    pub bytes: Vec<u8>,
    pub length: u64,
    pub session: Vec<u8>,
    pub unsettled: Vec<Vec<u8>>,
    pub applied: u64,
}

impl HostContent {
    pub fn of<C: be_block_content::LiveEdit>(content: &C) -> Self {
        let bytes = content.encode();
        let length = match C::LOADS {
            be_block_content::Loads::Whole => bytes.len() as u64,
            be_block_content::Loads::FirstPart => content.parts().length(),
        };
        Self {
            content_type: C::CONTENT_TYPE,
            bytes,
            length,
            session: content.session_state(),
            unsettled: Vec::new(),
            applied: 0,
        }
    }

    pub fn snapshot(self) -> Snapshot {
        Snapshot {
            content_type: self.content_type,
            bytes: self.bytes,
            length: self.length,
            session: self.session,
            unsettled: self.unsettled,
            applied: self.applied,
            reloads: 0,
        }
    }
}

type ContentOperation = (Option<Uuid>, FromEditor);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShownPresence {
    pub block: Option<Uuid>,
    pub kind: Uuid,
    pub value: Option<Vec<u8>>,
}

type Peers = (u64, Vec<PeerPresence>);

const PEER_MESSAGE_LIMIT: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeerMessage {
    pub from: u64,
    pub channel: Uuid,
    pub payload: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SentToPeers {
    pub block: Option<Uuid>,
    pub to: Option<u64>,
    pub channel: Uuid,
    pub payload: Vec<u8>,
}

#[derive(Default)]
struct PeerMessages {
    received: HashMap<Option<Uuid>, std::collections::VecDeque<(u64, PeerMessage)>>,
    count: u64,
    sent: Vec<SentToPeers>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeerPresence {
    pub client: u64,
    pub kind: Uuid,
    pub value: Vec<u8>,
}

#[derive(Clone, PartialEq)]
pub struct FileDrop {
    pub position: Pos2,
    pub files: Vec<PickedFile>,
    pub dropped: bool,
}

#[derive(Clone)]
pub(crate) enum Dragged {
    Block(BlockDrag),
    Files(FileDrop),
}

impl Dragged {
    pub(crate) fn dropped(&self) -> bool {
        match self {
            Self::Block(drag) => drag.dropped,
            Self::Files(drop) => drop.dropped,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpenRequest {
    pub block_id: Uuid,
    pub block_type: Uuid,
    pub via: Option<Uuid>,
    pub editor: Option<Uuid>,
    /// Where in the block to show it (a search hit's place).
    pub at: Option<be_sdk_api::SearchLocation>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PickerRequest {
    pub filter: BlockFilter,
    pub parent: BlockParent,
    pub sheet: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenameRequest {
    pub block: Uuid,
    pub sheet: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShowRequest {
    pub block_id: Uuid,
    pub block_type: Uuid,
    pub via: Option<Uuid>,
    pub editor: Option<Uuid>,
}

/// A block's version history to show, at a commit when named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryRequest {
    pub block_id: Uuid,
    pub commit: Option<[u8; 32]>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockHistory {
    pub head: Option<[u8; 32]>,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Undo stopped at the session restart that committed this; version history holds what
    /// came before.
    pub restarted_at: Option<[u8; 32]>,
    /// Edits made with another build of the block's type were lost when it opened.
    pub lost_edits: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredHead {
    pub commit: [u8; 32],
    pub content_type: Uuid,
    pub bytes: Vec<u8>,
}

/// A revision preview the host opened (`EditorHost::preview_revision`): a read-only block
/// showing a block as it was at a commit. Dropping it closes the preview.
pub struct RevisionPreview {
    pub block: Uuid,
    _held: host_services::RevisionPreview,
}

pub type HeadRead = Result<Option<StoredHead>, Failure>;

/// An account that may view the editor's own block, named (`EditorHost::watch_members`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockMember {
    pub account: Uuid,
    pub name: String,
    /// The name is on the account's contact card, which this device verified, or is the
    /// signed-in account's own; otherwise the server gave it, and could have changed it.
    pub verified: bool,
}

impl BlockMember {
    pub fn decode(member: be_sdk_api::BlockMember) -> Self {
        Self {
            account: Uuid::from_bytes(member.account),
            name: member.name,
            verified: member.verified,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArtifactState {
    pub block_id: Uuid,
    pub source_type: Uuid,
    pub source: Uuid,
    pub summary: Option<String>,
    pub error: Option<String>,
    pub regenerating: bool,
}

#[derive(Clone, Default, PartialEq)]
pub struct FocusedBlock {
    pub block_id: Option<Uuid>,
    pub block_type: Uuid,
    /// The editor it is shown with when one was asked for by id; `None` for its default.
    pub editor: Option<Uuid>,
    pub via: Vec<Uuid>,
}

impl FocusedBlock {
    fn same(&self, other: &Self) -> bool {
        self.block_id == other.block_id
            && self.block_type == other.block_type
            && self.editor == other.editor
            && self.via == other.via
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact {
    pub block_id: Uuid,
    pub block_type: Uuid,
    pub source: Uuid,
    /// The exporter of the source's editor that makes it.
    pub exporter: String,
}

/// The Export dialog an instance opened as (`opening-kind.export`): of block `source`, running
/// `exporter` from `settings` (empty for the exporter's own defaults).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportDialogRequest {
    pub source: Uuid,
    pub source_type: Uuid,
    pub exporter: String,
    pub settings: Vec<u8>,
}

/// A block a paste of `be3/blocks` placed (`EditorHost::paste_blocks`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pasted {
    pub block: Uuid,
    pub block_type: Uuid,
    /// The paste moved the block here from the parent it was cut from.
    pub moved: bool,
    /// The block a reference to it was cut from, still holding it, which
    /// the editor moves it out of rather than adding another reference.
    pub cut_from: Option<Uuid>,
}

#[derive(Clone, PartialEq)]
pub struct PickedFile {
    pub name: String,
    pub data: Vec<u8>,
}

type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Default)]
pub struct Waker(Arc<OnceLock<Wake>>);

impl Waker {
    pub fn wake(&self) {
        if let Some(wake) = self.0.get() {
            wake();
        }
    }

    pub fn install(&self, wake: impl Fn() + Send + Sync + 'static) -> bool {
        self.0.set(Arc::new(wake)).is_ok()
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let waker = Self::default();
        waker.install(wake);
        waker
    }

    pub fn counting(&self, count: Arc<std::sync::atomic::AtomicU64>) -> Self {
        let inner = self.clone();
        let waker = Self::default();
        waker.install(move || {
            count.fetch_add(1, std::sync::atomic::Ordering::Release);
            inner.wake();
        });
        waker
    }
}

struct PerformanceRecord {
    group: Arc<str>,
    measurement: PerformanceMeasurement,
}

#[derive(Clone)]
pub struct PerformanceReporter {
    group: Arc<str>,
    records: Arc<Mutex<Vec<PerformanceRecord>>>,
}

impl PerformanceReporter {
    pub fn measure(&self, name: impl Into<String>) -> PerformanceMeasurementGuard {
        PerformanceMeasurementGuard {
            reporter: self.clone(),
            name: name.into(),
            started: Instant::now(),
        }
    }

    pub fn record_duration(&self, name: impl Into<String>, duration: Duration) {
        self.record(PerformanceMeasurement::Duration {
            name: name.into(),
            nanoseconds: duration.as_nanos().min(u128::from(u64::MAX)) as u64,
        });
    }

    pub fn record_count(&self, name: impl Into<String>, count: u64) {
        self.record(PerformanceMeasurement::Count {
            name: name.into(),
            count,
        });
    }

    fn record(&self, measurement: PerformanceMeasurement) {
        self.records
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(PerformanceRecord {
                group: Arc::clone(&self.group),
                measurement,
            });
    }
}

pub struct PerformanceMeasurementGuard {
    reporter: PerformanceReporter,
    name: String,
    started: Instant,
}

impl Drop for PerformanceMeasurementGuard {
    fn drop(&mut self) {
        self.reporter
            .record_duration(std::mem::take(&mut self.name), self.started.elapsed());
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
enum Identity {
    Block([u8; 16]),
    WebView(WebViewId),
    Host(HostPanel),
    Window(HostWindowId),
    Creation([u8; 16], String),
    ArtifactSettings([u8; 16]),
    DockTab(be_sdk_api::DockTabPath),
    Picker(BlockFilter),
    Rename([u8; 16]),
    Export([u8; 16], String),
}

impl Identity {
    fn of(content: &ChildContent) -> Self {
        match content {
            ChildContent::Block { block_id, .. } => Self::Block(*block_id),
            ChildContent::WebView(web_view) => Self::WebView(*web_view),
            ChildContent::Host(panel) => Self::Host(*panel),
            ChildContent::Window(window) => Self::Window(*window),
            ChildContent::Creation { editor, template } => {
                Self::Creation(*editor, template.clone())
            }
            ChildContent::ArtifactSettings { block_id } => Self::ArtifactSettings(*block_id),
            ChildContent::DockTab(tab) => Self::DockTab(tab.clone()),
            ChildContent::Picker { filter, .. } => Self::Picker(filter.clone()),
            ChildContent::Rename(block_id) => Self::Rename(*block_id),
            ChildContent::Export { block_id, request } => {
                Self::Export(*block_id, request.exporter.clone())
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
enum ChildScope {
    View(ViewId),
    DockTab(u64),
}

type ChildKey = (ChildScope, Identity, u32);

#[derive(Default)]
struct Placing {
    placements: Vec<ChildPlacement>,
    occluders: Vec<Occluder>,
    ordinals: HashMap<(ChildScope, Identity), u32>,
    used: Vec<ChildKey>,
}

#[derive(Default)]
struct Children {
    placing: HashMap<ViewId, Placing>,
    identities: HashMap<ChildKey, ChildId>,
    tab_views: HashMap<u64, ViewId>,
    next: u64,
}

impl Children {
    fn identify(&mut self, view: ViewId, dock_tab: Option<u64>, identity: Identity) -> ChildId {
        let scope = match dock_tab {
            Some(tab) => {
                self.tab_views.insert(tab, view);
                ChildScope::DockTab(tab)
            }
            None => ChildScope::View(view),
        };
        let placing = self.placing.entry(view).or_default();
        let ordinal = {
            let ordinal = placing
                .ordinals
                .entry((scope, identity.clone()))
                .or_default();
            let current = *ordinal;
            *ordinal += 1;
            current
        };
        let key = (scope, identity, ordinal);
        let child = match self.identities.get(&key) {
            Some(child) => *child,
            None => {
                self.next += 1;
                let child = ChildId(self.next);
                self.identities.insert(key.clone(), child);
                child
            }
        };
        self.placing.entry(view).or_default().used.push(key);
        child
    }

    fn placed_in(&self, scope: ChildScope, view: ViewId) -> bool {
        match scope {
            ChildScope::View(held) => held == view,
            ChildScope::DockTab(tab) => self.tab_views.get(&tab) == Some(&view),
        }
    }
}

#[derive(Default)]
struct ViewDrops {
    dragged: Option<Dragged>,
    content: Option<Rect>,
}

#[derive(Clone, Copy)]
struct View {
    rect: Rect,
    scale: f32,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Pushed {
    Peers,
    Histories,
    Artifacts,
    Audio,
    Focus,
    Catalog,
    WebView,
    Shows,
    Version,
    Members,
    Watches,
    PeerMessages,
    Heads,
    Docks,
    Searches,
    /// The editor was opened at a place in its block (`take_reveal`).
    Reveal,
    /// A host component's block's host channel members came, spoke or went
    /// (`take_member_events`).
    MemberEvents,
    /// A Join member's host channel opened, closed or carried what the host said
    /// (`take_channel_events`).
    Channel,
    /// Whether this device hosts the editor's block changed (`hosting`).
    Hosting,
}

impl Pushed {
    pub const ALL: [Self; 19] = [
        Self::Peers,
        Self::Histories,
        Self::Artifacts,
        Self::Audio,
        Self::Focus,
        Self::Catalog,
        Self::WebView,
        Self::Shows,
        Self::Version,
        Self::Members,
        Self::Watches,
        Self::PeerMessages,
        Self::Heads,
        Self::Docks,
        Self::Searches,
        Self::Reveal,
        Self::MemberEvents,
        Self::Channel,
        Self::Hosting,
    ];
}

type Opening = Box<dyn FnOnce(&EditorHost, EditorInstanceId)>;

#[derive(Default)]
struct Watches {
    values: HashMap<TypeId, Rc<dyn Any>>,
    revisions: HashMap<TypeId, u64>,
    watched: HashSet<TypeId>,
    changed: crate::state::Callbacks<TypeId, dyn Fn()>,
    opening: Vec<Opening>,
    calls: Vec<Box<dyn FnOnce()>>,
}

/// Renders a representation of a copy on request (`EditorHost::copy`).
pub type ClipRender = Rc<dyn Fn(&str, Box<dyn FnOnce(Option<be_sdk_api::clipboard::ClipBody>)>)>;

/// Whether the editor offers sharing (`opening.offers-share`): true until its opening says
/// otherwise, so an editor made without one offers it.
#[derive(Clone)]
struct OffersShare(Rc<Cell<bool>>);

impl Default for OffersShare {
    fn default() -> Self {
        Self(Rc::new(Cell::new(true)))
    }
}

#[derive(Clone, Default)]
pub struct EditorHost {
    waker: Waker,
    shown_panels: Rc<RefCell<Vec<HostPanel>>>,
    /// What this editor tells the shell, in the order it made it (`shell-message`); the frame
    /// sends them in one `tell`.
    told: Rc<RefCell<Vec<ShellMessage>>>,
    watches: Rc<RefCell<Watches>>,
    picker: Rc<RefCell<Option<PickerRequest>>>,
    renaming: Rc<Cell<Option<RenameRequest>>>,
    picked: Rc<Cell<bool>>,
    card: Rc<Cell<bool>>,
    dialog_requests: Rc<RefCell<Vec<(Uuid, ShellDialog)>>>,
    history_requests: Rc<RefCell<Vec<HistoryRequest>>>,
    pushed: Rc<[Cell<u64>; Pushed::ALL.len()]>,
    on_pushed: Rc<crate::state::Callbacks<Pushed, dyn Fn()>>,
    extensions: Rc<RefCell<HashMap<TypeId, Rc<dyn Any>>>>,
    reads: Rc<Cell<u64>>,
    /// The last id given a gesture of this editor's (`LiveContent::begin_gesture`), unique
    /// across the blocks it edits.
    gestures: Rc<Cell<u64>>,
    opens: Rc<RefCell<Vec<OpenRequest>>>,
    reveal: Rc<RefCell<Option<be_sdk_api::SearchLocation>>>,
    member_events: Rc<RefCell<Vec<be_sdk_api::blocks::MemberEvent>>>,
    /// Opened as a Join member (`opening-kind.join`): no content, only the host channel.
    joined: Rc<Cell<bool>>,
    /// What the app's manifest says this editor can do (`editors.<name>.capabilities`).
    capabilities: Rc<RefCell<crate::EditorCapabilities>>,
    channel_events: Rc<RefCell<Vec<be_sdk_api::blocks::ChannelEvent>>>,
    hosting: Rc<Cell<Option<be_sdk_api::blocks::HostingHere>>>,
    shows: Rc<RefCell<Vec<ShowRequest>>>,
    focused: Rc<RefCell<FocusedBlock>>,
    reported_focus: Rc<RefCell<Option<FocusedBlock>>>,
    artifacts: Rc<RefCell<HashMap<Uuid, ArtifactState>>>,
    watched_artifacts: Rc<RefCell<Vec<Uuid>>>,
    histories: Rc<RefCell<HashMap<Uuid, BlockHistory>>>,
    watched_history: Rc<RefCell<Vec<Uuid>>>,
    heads: Rc<RefCell<HashMap<Uuid, HeadRead>>>,
    watched_heads: Rc<RefCell<Vec<Uuid>>>,
    /// A watch of history, heads, artifacts or version changed since `take_block_subjects`.
    subjects_changed: Rc<Cell<bool>>,
    searches: Rc<RefCell<HashMap<crate::Search, crate::SearchResults>>>,
    /// Each search watched, with how many watch it.
    watched_searches: Rc<RefCell<std::collections::BTreeMap<crate::Search, usize>>>,
    reported_searches: Rc<RefCell<Option<Vec<crate::Search>>>>,
    simulated_access: Rc<RefCell<Vec<(Uuid, AccessLevel)>>>,
    version_status: Rc<RefCell<Option<be_sdk_api::VersionStatus>>>,
    version_watched: Rc<Cell<bool>>,
    // The block's members or why the host could not list them, absent until it answers.
    #[allow(clippy::type_complexity)]
    members: Rc<RefCell<Option<Result<Vec<BlockMember>, Failure>>>>,
    members_watched: Rc<Cell<bool>>,
    shows_watched: Rc<Cell<bool>>,
    block_types: Rc<RefCell<Rc<BlockCatalog>>>,
    block_types_known: Rc<Cell<bool>>,
    instance: Rc<Cell<Option<EditorInstanceId>>>,
    tasks: Rc<RefCell<Vec<Task>>>,
    editable: Rc<Cell<bool>>,
    block_type: Rc<Cell<Option<Uuid>>>,
    client_id: Rc<Cell<Uuid>>,
    view_block: Rc<Cell<Option<Uuid>>>,
    view: Rc<Cell<Option<View>>>,
    handles_dismiss: Rc<Cell<bool>>,
    dismiss_requested: Rc<Cell<bool>>,
    host_palette: Rc<Cell<bool>>,
    performance: Arc<Mutex<Vec<PerformanceRecord>>>,
    showing: Rc<Cell<Option<be_sdk_api::View>>>,
    drops: Rc<RefCell<HashMap<ViewId, ViewDrops>>>,
    children: Rc<RefCell<Children>>,
    child_statuses: Rc<RefCell<HashMap<ChildId, ChildStatus>>>,
    plays_audio: Rc<Cell<bool>>,
    audio_status: Rc<RefCell<AudioStatus>>,
    web_view_commands: Rc<RefCell<Vec<(WebViewId, WebViewCommand)>>>,
    web_view_events: Rc<RefCell<Vec<(WebViewId, WebViewEvent)>>>,
    presenting: Rc<Cell<bool>>,
    /// The last edit sent toward a state edited by hand (`edit_content_toward`), and what the
    /// replica answered of the latest of them (`ToEditor::EditedToward`), by their ids.
    edits_toward: Rc<RefCell<EditsToward>>,
    child_details: Rc<RefCell<HashSet<ChildId>>>,
    child_focuses: Rc<RefCell<HashSet<ChildId>>>,
    menus: Rc<RefCell<std::collections::BTreeMap<ViewId, Vec<MenuEntry>>>>,
    menu_picks: Rc<RefCell<Vec<(ViewId, String)>>>,
    child_anchors: Rc<RefCell<HashMap<ChildId, Rect>>>,
    chrome: Rc<Cell<Option<bool>>>,
    placed_content: Rc<Cell<Option<Rect>>>,
    frame_anchor: Rc<Cell<Option<Rect>>>,
    spec_anchor: Rc<Cell<Option<Option<Rect>>>>,
    held_clip: Rc<RefCell<Option<(u64, ClipRender)>>>,
    next_copy: Rc<Cell<u64>>,
    next_frame: Rc<RefCell<HashMap<Option<ViewId>, Duration>>>,
    content_updates: Rc<RefCell<HashMap<Option<Uuid>, Vec<ToEditor>>>>,
    /// The projection of each block other than the instance's own, while one is held: every
    /// editor of the instance shares it, since all take the block's one queue of updates.
    projections: Rc<RefCell<HashMap<Uuid, std::rc::Weak<dyn std::any::Any>>>>,
    followed: Rc<RefCell<HashMap<Option<Uuid>, usize>>>,
    asked: Rc<RefCell<HashSet<Option<Uuid>>>>,
    content_operations: Rc<RefCell<Vec<ContentOperation>>>,
    resend_requests: Rc<RefCell<Vec<Option<Uuid>>>>,
    watched_content: Rc<RefCell<std::collections::BTreeMap<Uuid, Uuid>>>,
    seeded: Rc<RefCell<Vec<SeededContent>>>,
    shown: Rc<RefCell<Vec<ShownPresence>>>,
    peers: Rc<RefCell<HashMap<Option<Uuid>, Peers>>>,
    next_peers: Rc<Cell<u64>>,
    peer_messages: Rc<RefCell<PeerMessages>>,
    reported_content: Rc<RefCell<Option<std::collections::BTreeMap<Uuid, Uuid>>>>,
    graph: Rc<crate::graph::GraphState>,
    account: Rc<Cell<Uuid>>,
    organization: Rc<Cell<Uuid>>,
    offers_share: OffersShare,
    page_origin: Rc<RefCell<String>>,
    module: Rc<RefCell<std::rc::Weak<crate::module::ModuleState>>>,
    settings_draft: Rc<RefCell<Option<crate::SettingsDraft>>>,
    pub(crate) docks: Rc<RefCell<crate::docks::Docks>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SeededContent {
    pub block: Uuid,
    pub content_type: Uuid,
    pub bytes: Vec<u8>,
    pub replace: bool,
}

impl EditorHost {
    pub(crate) fn new(waker: Waker) -> Self {
        Self {
            waker,
            ..Self::default()
        }
    }

    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// What the app's manifest says this editor can do (`editors.<name>.capabilities`), such as
    /// whether the host gives it a camera (`pan_and_zoom`).
    pub fn capabilities(&self) -> crate::EditorCapabilities {
        *self.capabilities.borrow()
    }

    /// As the manifest says; a test harness sets it for the editor it runs.
    pub fn set_capabilities(&self, capabilities: crate::EditorCapabilities) {
        *self.capabilities.borrow_mut() = capabilities;
    }

    pub fn revision(&self, pushed: Pushed) -> u64 {
        self.read();
        self.pushed[pushed as usize].get()
    }

    pub(crate) fn push(&self, pushed: Pushed) {
        let revision = &self.pushed[pushed as usize];
        revision.set(revision.get() + 1);
        self.changed();
        for run in self.on_pushed.of([&pushed]) {
            run();
        }
    }

    pub fn on_pushed(&self, pushed: Pushed, run: impl Fn() + 'static) -> Subscription {
        self.on_pushed.add(pushed, Rc::new(run))
    }

    pub fn extension<T: Default + 'static>(&self) -> Rc<T> {
        let held = self
            .extensions
            .borrow()
            .get(&TypeId::of::<T>())
            .cloned()
            .and_then(|held| held.downcast::<T>().ok());
        if let Some(held) = held {
            return held;
        }
        let made = Rc::new(T::default());
        self.extensions
            .borrow_mut()
            .insert(TypeId::of::<T>(), Rc::clone(&made) as Rc<dyn Any>);
        made
    }

    /// A flag raised whenever anything the editor mirrors from the host changes, or the
    /// graph defers a change until the next frame, and raised to begin with: an editor's
    /// frame reads the host only when its flag is up, and takes it down.
    pub fn change_flag(&self) -> Rc<Cell<bool>> {
        self.graph.changes.flag()
    }

    fn changed(&self) {
        self.graph.changes.raise();
    }

    /// How many times anything read the state the host pushed (every getter an editor's
    /// frame can reach counts). A test hook: tests check an editor's frame with nothing
    /// pushed reads nothing.
    #[doc(hidden)]
    pub fn reads(&self) -> u64 {
        self.reads.get()
    }

    fn read(&self) {
        self.reads.set(self.reads.get() + 1);
    }

    /// An id for a new gesture of this editor's.
    pub(crate) fn next_gesture(&self) -> u64 {
        self.gestures.set(self.gestures.get() + 1);
        self.gestures.get()
    }

    pub fn performance(&self, group: impl Into<String>) -> PerformanceReporter {
        PerformanceReporter {
            group: Arc::from(group.into()),
            records: Arc::clone(&self.performance),
        }
    }

    pub fn open_block(&self, block_id: Uuid, block_type: Uuid) {
        self.push_open(block_id, block_type, None, None, None);
    }

    pub fn open_block_with(&self, block_id: Uuid, block_type: Uuid, editor: Uuid) {
        self.push_open(block_id, block_type, None, Some(editor), None);
    }

    pub fn open_block_via(&self, block_id: Uuid, block_type: Uuid, container: Uuid) {
        self.push_open(block_id, block_type, Some(container), None, None);
    }

    /// Opens a block at a place in it, a search hit's, which its editor selects where it can.
    pub fn open_block_at(&self, block_id: Uuid, block_type: Uuid, at: be_sdk_api::SearchLocation) {
        self.push_open(block_id, block_type, None, None, Some(at));
    }

    fn push_open(
        &self,
        block_id: Uuid,
        block_type: Uuid,
        via: Option<Uuid>,
        editor: Option<Uuid>,
        at: Option<be_sdk_api::SearchLocation>,
    ) {
        self.opens.borrow_mut().push(OpenRequest {
            block_id,
            block_type,
            via,
            editor,
            at,
        });
    }

    /// The editor was opened at this place in its block (`Pushed::Reveal`): the latest, taken
    /// once.
    pub fn take_reveal(&self) -> Option<be_sdk_api::SearchLocation> {
        self.reveal.borrow_mut().take()
    }

    pub(crate) fn reveal(&self, at: be_sdk_api::SearchLocation) {
        *self.reveal.borrow_mut() = Some(at);
        self.push(Pushed::Reveal);
    }

    /// What a host component's block's host channel members did since this was last taken
    /// (`Pushed::MemberEvents`; guides/blocks/hosted.md, "Hosting"), in order.
    pub fn take_member_events(&self) -> Vec<be_sdk_api::blocks::MemberEvent> {
        std::mem::take(&mut self.member_events.borrow_mut())
    }

    pub(crate) fn member(&self, event: be_sdk_api::blocks::MemberEvent) {
        self.member_events.borrow_mut().push(event);
        self.push(Pushed::MemberEvents);
    }

    /// Whether the editor opened as a Join member of its block (`opening-kind.join`;
    /// guides/blocks/hosted.md, "Hosting"): it is given no content, and speaks to whoever hosts
    /// the block on its host channel (`take_channel_events`, `tell_host`).
    pub fn joined(&self) -> bool {
        self.joined.get()
    }

    pub(crate) fn set_joined(&self, joined: bool) {
        self.joined.set(joined);
    }

    /// What a Join member's host channel did since this was last taken (`Pushed::Channel`), in
    /// order: opened to the account that hosts, closed, or carried what the host said.
    pub fn take_channel_events(&self) -> Vec<be_sdk_api::blocks::ChannelEvent> {
        std::mem::take(&mut self.channel_events.borrow_mut())
    }

    pub(crate) fn channel(&self, event: be_sdk_api::blocks::ChannelEvent) {
        self.channel_events.borrow_mut().push(event);
        self.push(Pushed::Channel);
    }

    /// Whether this device hosts the editor's block (guides/blocks/hosted.md, "Hosting"): runs
    /// its host component, and keeps hosting it after its editors here close
    /// (`keep_hosting`). `No` until the host says otherwise.
    pub fn hosting(&self) -> be_sdk_api::blocks::HostingHere {
        self.hosting
            .get()
            .unwrap_or(be_sdk_api::blocks::HostingHere::No)
    }

    pub(crate) fn set_hosting(&self, hosting: be_sdk_api::blocks::HostingHere) {
        self.hosting.set(Some(hosting));
        self.push(Pushed::Hosting);
    }

    /// Keeps this device hosting `block_id` after its last editor here closes, or no longer.
    pub fn keep_hosting(&self, block_id: Uuid, keep: bool) {
        self.command(block_id, BlockCommand::KeepHosting(keep));
    }

    /// A Join member tells the host of `block_id` `payload`, sealed on its channel: lost while
    /// the channel is not open.
    pub fn tell_host(&self, block_id: Uuid, payload: Vec<u8>) {
        self.command(block_id, BlockCommand::TellHost(payload));
    }

    /// A host component tells `member` of its block's host channel `payload`, sealed on the
    /// member's channel by the host.
    pub fn tell_member(&self, block_id: Uuid, member: u64, payload: Vec<u8>) {
        self.command(
            block_id,
            BlockCommand::TellMember(be_sdk_api::blocks::MemberSaid { member, payload }),
        );
    }

    pub fn take_show_requests(&self) -> Vec<ShowRequest> {
        self.shows_watched.set(true);
        std::mem::take(&mut self.shows.borrow_mut())
    }

    pub(crate) fn wants_shows(&self) -> bool {
        self.shows_watched.get()
    }

    /// What the host asked this shell to show of blocks' version history.
    pub fn take_history_requests(&self) -> Vec<HistoryRequest> {
        self.shows_watched.set(true);
        std::mem::take(&mut self.history_requests.borrow_mut())
    }

    pub(crate) fn history_requested(&self, request: HistoryRequest) {
        self.history_requests.borrow_mut().push(request);
        self.push(Pushed::Shows);
    }

    pub fn take_dialog_requests(&self) -> Vec<(Uuid, ShellDialog)> {
        std::mem::take(&mut self.dialog_requests.borrow_mut())
    }

    pub fn show_dialog(&self, block_id: Uuid, dialog: ShellDialog) {
        self.dialog_requests.borrow_mut().push((block_id, dialog));
        self.push(Pushed::Shows);
    }

    pub fn renaming(&self) -> Option<RenameRequest> {
        self.renaming.get()
    }

    pub(crate) fn set_renaming(&self, rename: RenameRequest) {
        self.renaming.set(Some(rename));
        self.push(Pushed::Shows);
    }

    pub fn picker(&self) -> Option<PickerRequest> {
        self.picker.borrow().clone()
    }

    pub(crate) fn set_picker(&self, picker: PickerRequest) {
        *self.picker.borrow_mut() = Some(picker);
        self.push(Pushed::Shows);
    }

    pub fn answer_pick(&self, answer: BlockPick) {
        if !self.picked.replace(true) {
            self.tell(ShellMessage::Picked(answer));
            self.changed();
        }
    }

    pub fn show_card(&self, card: bool) {
        if self.card.replace(card) != card {
            self.changed();
        }
    }

    pub(crate) fn card(&self) -> bool {
        self.read();
        self.card.get()
    }

    pub fn commit_child(&self, child: ChildId, parent: BlockParent, name: Option<String>) {
        self.tell(ShellMessage::CommitChild(ChildCreation {
            child,
            parent: parent.encode(),
            name,
        }));
        self.changed();
    }

    pub fn take_panel_requests(&self) -> Vec<HostPanel> {
        self.shows_watched.set(true);
        std::mem::take(&mut self.shown_panels.borrow_mut())
    }

    pub fn show_panel(&self, panel: HostPanel) {
        self.shown_panels.borrow_mut().push(panel);
        self.push(Pushed::Shows);
    }

    pub fn watched<W: Watched>(&self) -> Option<W::Value> {
        self.watch::<W>();
        self.watches
            .borrow()
            .values
            .get(&TypeId::of::<W>())
            .and_then(|value| value.downcast_ref::<W::Value>())
            .cloned()
    }

    pub fn offers<W: Watched>(&self) -> bool {
        self.watch::<W>();
        self.watches
            .borrow()
            .values
            .contains_key(&TypeId::of::<W>())
    }

    fn watch<W: Watched>(&self) {
        let mut watches = self.watches.borrow_mut();
        if !watches.watched.insert(TypeId::of::<W>()) {
            return;
        }
        watches
            .opening
            .push(Box::new(|host: &EditorHost, instance| {
                let host = host.clone();
                crate::asked::follow::<W>(Some(instance), move |value| {
                    host.set_watched::<W>(&value)
                });
            }));
    }

    /// Opens a watch of `W` of its own and calls `each` with every value the host gives it,
    /// until the task is cancelled or the editor closes, which closes the watch. Unlike
    /// `watched`, whose one watch stays open for the editor's life, each call opens a new
    /// watch: for a watch whose opening starts something on the host, as an input capture's
    /// does.
    pub fn follow_watch<W: Watched>(&self, each: impl FnMut(W::Value) + 'static) -> Task {
        let task = Task::default();
        let started = task.clone();
        self.watches
            .borrow_mut()
            .opening
            .push(Box::new(move |host: &EditorHost, instance| {
                let host = host.clone();
                let mut each = each;
                crate::asked::run(&started, async move {
                    let watch = asking(Some(instance), W::open);
                    while let Ok(value) = watch.next().await {
                        each(value);
                        host.changed();
                        host.waker.wake();
                    }
                });
            }));
        let mut tasks = self.tasks.borrow_mut();
        tasks.retain(|task| !task.is_finished());
        tasks.push(task.clone());
        drop(tasks);
        self.changed();
        task
    }

    pub fn set_watched<W: Watched>(&self, value: &W::Value) {
        let mut watches = self.watches.borrow_mut();
        let key = TypeId::of::<W>();
        if watches
            .values
            .get(&key)
            .and_then(|held| held.downcast_ref::<W::Value>())
            == Some(value)
        {
            return;
        }
        *watches.revisions.entry(key).or_default() += 1;
        watches.values.insert(key, Rc::new(value.clone()));
        let runs = watches.changed.of([&key]);
        drop(watches);
        self.push(Pushed::Watches);
        for run in runs {
            run();
        }
        // A value comes from a task, not from a call the host made to the editor, so nothing
        // else tells the runtime this editor has a frame to draw: without it the page keeps
        // what it showed until something else wakes the editor.
        self.waker.wake();
    }

    pub fn on_watched<W: Watched>(&self, run: impl Fn() + 'static) -> Subscription {
        self.on_watched_of(TypeId::of::<W>(), run)
    }

    pub fn on_watched_of(&self, watch: TypeId, run: impl Fn() + 'static) -> Subscription {
        self.watches.borrow().changed.add(watch, Rc::new(run))
    }

    pub fn watch_revision<W: Watched>(&self) -> u64 {
        self.watch_revision_of(TypeId::of::<W>())
    }

    pub fn watch_revision_of(&self, watch: TypeId) -> u64 {
        self.read();
        self.watches
            .borrow()
            .revisions
            .get(&watch)
            .copied()
            .unwrap_or_default()
    }

    pub(crate) fn take_watch_openings(&self) -> Vec<Opening> {
        std::mem::take(&mut self.watches.borrow_mut().opening)
    }

    pub fn act(&self, call: impl FnOnce() + 'static) {
        self.watches.borrow_mut().calls.push(Box::new(call));
        self.changed();
    }

    pub(crate) fn take_acts(&self) -> Vec<Box<dyn FnOnce()>> {
        std::mem::take(&mut self.watches.borrow_mut().calls)
    }

    pub fn show_block(&self, request: ShowRequest) {
        self.shows.borrow_mut().push(request);
        self.push(Pushed::Shows);
    }

    pub fn focused_block(&self) -> FocusedBlock {
        self.focused.borrow().clone()
    }

    pub fn report_focus(&self, focused: FocusedBlock) {
        if self.focused.borrow().same(&focused) {
            return;
        }
        *self.focused.borrow_mut() = focused;
        self.push(Pushed::Focus);
        self.tell_focus();
        self.waker.wake();
    }

    /// Tells the shell where the editor's focus is, unless it was the last it told.
    pub(crate) fn tell_focus(&self) {
        let focused = self.focused.borrow().clone();
        let mut reported = self.reported_focus.borrow_mut();
        if reported.as_ref().is_some_and(|last| last.same(&focused)) {
            return;
        }
        *reported = Some(focused.clone());
        drop(reported);
        self.tell_latest(ShellMessage::Focused(be_sdk_api::shell_types::Focus {
            block_id: focused.block_id.map(Uuid::into_bytes),
            block_type: focused.block_type.into_bytes(),
            editor: focused.editor.map(Uuid::into_bytes),
            via: focused.via.into_iter().map(Uuid::into_bytes).collect(),
        }));
    }

    pub fn watch_artifacts(&self, blocks: impl IntoIterator<Item = Uuid>) {
        let mut blocks: Vec<Uuid> = blocks.into_iter().collect();
        blocks.sort();
        blocks.dedup();
        let mut watched = self.watched_artifacts.borrow_mut();
        if *watched != blocks {
            *watched = blocks;
            self.subjects_changed.set(true);
        }
    }

    pub fn artifact(&self, block_id: Uuid) -> Option<ArtifactState> {
        self.artifacts.borrow().get(&block_id).cloned()
    }

    pub fn watch_history(&self, blocks: impl IntoIterator<Item = Uuid>) {
        let mut watched = self.watched_history.borrow_mut();
        let before = watched.len();
        watched.extend(blocks);
        watched.sort();
        watched.dedup();
        if watched.len() != before {
            self.subjects_changed.set(true);
        }
    }

    pub fn history(&self, block_id: Uuid) -> BlockHistory {
        self.histories
            .borrow()
            .get(&block_id)
            .copied()
            .unwrap_or_default()
    }

    pub fn set_histories(&self, states: impl IntoIterator<Item = (Uuid, BlockHistory)>) {
        *self.histories.borrow_mut() = states.into_iter().collect();
        self.push(Pushed::Histories);
    }

    pub fn set_history(&self, block_id: Uuid, history: BlockHistory) {
        self.histories.borrow_mut().insert(block_id, history);
        self.push(Pushed::Histories);
    }

    pub fn watch_head(&self, block: Uuid) {
        let mut watched = self.watched_heads.borrow_mut();
        if !watched.contains(&block) {
            watched.push(block);
            watched.sort();
            self.subjects_changed.set(true);
        }
    }

    pub fn head(&self, block: Uuid) -> Option<HeadRead> {
        self.heads.borrow().get(&block).cloned()
    }

    pub fn set_head(&self, block: Uuid, head: HeadRead) {
        self.heads.borrow_mut().insert(block, head);
        self.push(Pushed::Heads);
    }

    /// Asks for a search's results (`search`), until as many `unwatch_search` calls let go.
    pub fn watch_search(&self, search: crate::Search) {
        *self
            .watched_searches
            .borrow_mut()
            .entry(search)
            .or_default() += 1;
    }

    pub fn unwatch_search(&self, search: &crate::Search) {
        let mut watched = self.watched_searches.borrow_mut();
        if let Some(count) = watched.get_mut(search) {
            *count -= 1;
            if *count == 0 {
                watched.remove(search);
                self.searches.borrow_mut().remove(search);
            }
        }
    }

    /// A watched search's latest results; none until the host answers.
    pub fn search(&self, search: &crate::Search) -> Option<crate::SearchResults> {
        self.searches.borrow().get(search).cloned()
    }

    pub(crate) fn take_search_watch(&self) -> Option<Vec<crate::Search>> {
        let searches: Vec<crate::Search> = self.watched_searches.borrow().keys().cloned().collect();
        let mut reported = self.reported_searches.borrow_mut();
        if reported
            .as_ref()
            .map_or(searches.is_empty(), |reported| *reported == searches)
        {
            return None;
        }
        *reported = Some(searches.clone());
        Some(searches)
    }

    pub fn set_search(&self, search: crate::Search, results: crate::SearchResults) {
        if !self.watched_searches.borrow().contains_key(&search) {
            return;
        }
        self.searches.borrow_mut().insert(search, results);
        self.push(Pushed::Searches);
    }

    pub fn undo(&self, block_id: Uuid) {
        self.command(block_id, BlockCommand::Undo);
    }

    pub fn redo(&self, block_id: Uuid) {
        self.command(block_id, BlockCommand::Redo);
    }

    pub fn set_artifact(&self, block_id: Uuid, state: Option<ArtifactState>) {
        let mut artifacts = self.artifacts.borrow_mut();
        match state {
            Some(state) => artifacts.insert(block_id, state),
            None => artifacts.remove(&block_id),
        };
        drop(artifacts);
        self.push(Pushed::Artifacts);
    }

    pub fn regenerate_artifact(&self, block_id: Uuid) {
        self.artifact_command(block_id, ArtifactAction::Regenerate);
    }

    pub fn unlink_artifact(&self, block_id: Uuid) {
        self.artifact_command(block_id, ArtifactAction::Unlink);
    }

    fn artifact_command(&self, block_id: Uuid, action: ArtifactAction) {
        self.command(block_id, BlockCommand::Artifact { action });
    }

    pub fn close_editor(&self, block_id: Uuid) {
        self.command(block_id, BlockCommand::CloseEditor);
    }

    pub fn simulate_access(&self, block_id: Uuid, access: AccessLevel) {
        self.simulated_access.borrow_mut().push((block_id, access));
    }

    pub(crate) fn take_simulated_access(&self) -> Vec<(Uuid, AccessLevel)> {
        std::mem::take(&mut self.simulated_access.borrow_mut())
    }

    /// Asks the host to act on a block (`blocks.act`), after everything the editor asked of
    /// the graph before, which goes in the same queue.
    fn command(&self, block_id: Uuid, command: BlockCommand) {
        self.graph.push(crate::GraphCommand::Act {
            id: block_id,
            command,
        });
    }

    /// Tells the shell `message`, after what the editor told it before.
    pub(crate) fn tell(&self, message: ShellMessage) {
        self.told.borrow_mut().push(message);
    }

    /// Tells the shell `message` in place of one of its kind still waiting to be sent, where
    /// only the latest matters (where the focus is, whether a drag is taken, a paste asked).
    fn tell_latest(&self, message: ShellMessage) {
        let kind = std::mem::discriminant(&message);
        let mut told = self.told.borrow_mut();
        told.retain(|waiting| std::mem::discriminant(waiting) != kind);
        told.push(message);
    }

    /// Takes what the editor told the shell, in the order it told it.
    pub fn take_told(&self) -> Vec<ShellMessage> {
        std::mem::take(&mut self.told.borrow_mut())
    }

    pub(crate) fn set_focused_block(&self, focused: FocusedBlock) {
        *self.focused.borrow_mut() = focused;
        self.push(Pushed::Focus);
        self.tell_focus();
    }

    pub fn drag_block(&self, block_id: Uuid, block_type: Uuid) {
        self.tell(ShellMessage::DragBlock(DragStart {
            block_id: block_id.into_bytes(),
            block_type: block_type.into_bytes(),
        }));
    }

    pub fn share_block(&self, block_id: Uuid) {
        self.command(block_id, BlockCommand::Share);
    }

    /// Shows the Export dialog of `block_id`, running its editor's exporter `exporter` from
    /// `settings` (empty for the exporter's defaults; guides/apps/editor.md, "Exporting").
    pub fn export_block_with(&self, block_id: Uuid, exporter: &str, settings: Vec<u8>) {
        self.command(
            block_id,
            BlockCommand::Export(be_sdk_api::ExportRequest {
                exporter: exporter.to_owned(),
                settings,
            }),
        );
    }

    pub fn leave_block(&self, block_id: Uuid) {
        self.command(block_id, BlockCommand::Leave);
    }

    pub fn unlink_block(&self, block_id: Uuid, container: Uuid) {
        self.command(
            block_id,
            BlockCommand::Unlink {
                container: container.into_bytes(),
            },
        );
    }

    /// Asks the host to show the block's version history, at `commit` when named.
    pub fn show_history(&self, block_id: Uuid, commit: Option<[u8; 32]>) {
        self.command(block_id, BlockCommand::History(commit));
    }

    pub fn restore_block(&self, block_id: Uuid) {
        self.command(block_id, BlockCommand::Restore);
    }

    pub fn delete_block(&self, block_id: Uuid, block_type: Uuid, source: BlockParent) {
        self.command(
            block_id,
            BlockCommand::Delete {
                block_type: block_type.into_bytes(),
                source: source.encode(),
            },
        );
    }

    pub fn move_block(
        &self,
        block_id: Uuid,
        block_type: Uuid,
        source: BlockParent,
        destination: Uuid,
        is_reference: bool,
    ) {
        self.command(
            block_id,
            BlockCommand::Move {
                block_type: block_type.into_bytes(),
                source: source.encode(),
                destination: destination.into_bytes(),
                is_reference,
            },
        );
    }

    pub fn reorder_block(&self, block_id: Uuid, parent: Uuid, after: Option<Uuid>) {
        self.command(
            block_id,
            BlockCommand::Reorder {
                parent: parent.into_bytes(),
                after: after.map(Uuid::into_bytes),
            },
        );
    }

    pub fn place_block(&self, block_id: Uuid, block_type: Uuid, parent: Uuid, linked: bool) {
        self.command(
            block_id,
            BlockCommand::Place {
                block_type: block_type.into_bytes(),
                parent: parent.into_bytes(),
                linked,
            },
        );
    }

    pub fn version(&self, block_id: Uuid, command: be_sdk_api::VersionCommand) {
        self.command(block_id, BlockCommand::Version(command));
    }

    pub fn set_version_status(&self, status: be_sdk_api::VersionStatus) {
        *self.version_status.borrow_mut() = Some(status);
        self.push(Pushed::Version);
    }

    pub fn watch_version(&self) {
        if !self.version_watched.replace(true) {
            self.subjects_changed.set(true);
        }
    }

    pub fn set_members(&self, members: Result<Vec<BlockMember>, Failure>) {
        *self.members.borrow_mut() = Some(members);
        self.push(Pushed::Members);
    }

    /// Asks for the accounts that may view the editor's own block, named (`members`).
    pub fn watch_members(&self) {
        if !self.members_watched.replace(true) {
            self.subjects_changed.set(true);
        }
    }

    /// The members of the editor's own block, none until the host answers.
    pub fn members(&self) -> Option<Result<Vec<BlockMember>, Failure>> {
        self.members.borrow().clone()
    }

    /// Everything the editor watches through `block-watch`, once it changed since the last
    /// call.
    pub(crate) fn take_block_subjects(
        &self,
    ) -> Option<std::collections::BTreeSet<crate::link::Subject>> {
        use crate::link::Subject;
        let graph = self.graph.take_watch_changed();
        if !(self.subjects_changed.replace(false) || graph) {
            return None;
        }
        let mut subjects: std::collections::BTreeSet<Subject> = self
            .graph
            .watched()
            .into_iter()
            .map(Subject::Blocks)
            .collect();
        subjects.extend(
            self.watched_history
                .borrow()
                .iter()
                .copied()
                .map(Subject::History),
        );
        subjects.extend(
            self.watched_heads
                .borrow()
                .iter()
                .copied()
                .map(Subject::Head),
        );
        subjects.extend(
            self.watched_artifacts
                .borrow()
                .iter()
                .copied()
                .map(Subject::Artifact),
        );
        if self.version_watched.get() {
            subjects.insert(Subject::Version);
        }
        if self.members_watched.get() {
            subjects.insert(Subject::Members);
        }
        Some(subjects)
    }

    pub fn version_status(&self) -> be_sdk_api::VersionStatus {
        self.version_status.borrow().clone().unwrap_or_default()
    }

    pub fn version_known(&self) -> bool {
        self.version_status.borrow().is_some()
    }

    pub fn block_types_known(&self) -> bool {
        self.block_types_known.get()
    }

    pub fn block_types(&self) -> Rc<BlockCatalog> {
        Rc::clone(&self.block_types.borrow())
    }

    pub fn editable(&self) -> bool {
        self.read();
        self.editable.get()
    }

    pub fn block_type(&self) -> Option<Uuid> {
        self.block_type.get()
    }

    pub fn set_block_type(&self, block_type: Uuid) {
        self.block_type.set(Some(block_type));
    }

    pub fn set_block_content(&self, content: HostContent) {
        self.update_content(None, ToEditor::Snapshot(content.snapshot()));
    }

    pub fn set_content_of(&self, block: Uuid, content: HostContent) {
        self.update_content(Some(block), ToEditor::Snapshot(content.snapshot()));
    }

    pub fn push_content_operations(&self, operations: Vec<EditorOperation>) {
        self.update_content(None, ToEditor::Operations(operations));
    }

    pub fn push_content_operations_of(&self, block: Uuid, operations: Vec<EditorOperation>) {
        self.update_content(Some(block), ToEditor::Operations(operations));
    }

    pub fn receive_from_replica(&self, block: Option<Uuid>, message: ToEditor) {
        match message {
            ToEditor::Presence { peers, .. } => self.set_peers(
                block,
                peers
                    .into_iter()
                    .map(|peer| PeerPresence {
                        client: peer.client,
                        kind: peer.kind,
                        value: peer.value,
                    })
                    .collect(),
            ),
            ToEditor::PeerMessages(messages) => self.push_peer_messages(
                block,
                messages
                    .into_iter()
                    .map(|message| PeerMessage {
                        from: message.from,
                        channel: message.channel,
                        payload: message.payload,
                    })
                    .collect(),
            ),
            ToEditor::EditedToward { id, result } => {
                self.edits_toward.borrow_mut().answered(id, result);
                self.changed();
            }
            content @ (ToEditor::Snapshot(_)
            | ToEditor::GestureEnded { .. }
            | ToEditor::Operations(_)
            | ToEditor::Range { .. }
            | ToEditor::PartPut { .. }
            | ToEditor::Appended { .. }
            | ToEditor::Logged(_)
            | ToEditor::Refused(_)
            | ToEditor::LogRead { .. }
            | ToEditor::Lacking { .. }
            | ToEditor::Failed(_)) => {
                // Its own content will not open: the edits toward a state edited by hand it
                // sent and has no answer to are refused (a replica that opens later and takes
                // one answers it again, which stands).
                if let ToEditor::Failed(reason) = &content
                    && block.is_none()
                    && self.edits_toward.borrow_mut().failed(reason)
                {
                    self.changed();
                }
                if self.followed.borrow().contains_key(&block) {
                    self.update_content(block, content);
                }
            }
        }
    }

    fn update_content(&self, block: Option<Uuid>, update: ToEditor) {
        self.content_updates
            .borrow_mut()
            .entry(block)
            .or_default()
            .push(update);
        self.changed();
    }

    pub fn updated_content(&self) -> Vec<Option<Uuid>> {
        self.read();
        self.content_updates.borrow().keys().copied().collect()
    }

    pub fn take_content_updates(&self, block: Option<Uuid>) -> Vec<ToEditor> {
        self.content_updates
            .borrow_mut()
            .remove(&block)
            .unwrap_or_default()
    }

    pub(crate) fn follow(&self, block: Option<Uuid>) {
        *self.followed.borrow_mut().entry(block).or_default() += 1;
        self.asked.borrow_mut().insert(block);
        self.request_content_resend(block);
    }

    pub(crate) fn unfollow(&self, block: Option<Uuid>) {
        let mut followed = self.followed.borrow_mut();
        let Some(count) = followed.get_mut(&block) else {
            return;
        };
        *count -= 1;
        if *count == 0 {
            followed.remove(&block);
            self.content_updates.borrow_mut().remove(&block);
        }
    }

    pub fn ask_for_peers(&self, block: Option<Uuid>) {
        if self.asked.borrow_mut().insert(block) {
            self.request_content_resend(block);
        }
    }

    pub(crate) fn send_to_replica(&self, block: Option<Uuid>, message: FromEditor) {
        match message {
            FromEditor::Resend => self.request_content_resend(block),
            FromEditor::ShowPresence { kind, value } => self.show_presence(block, kind, value),
            FromEditor::SendToPeers {
                to,
                channel,
                payload,
            } => self.send_to_peers(block, to, channel, payload),
            // In order with the operations: it says which were made before a reload.
            message @ (FromEditor::Operate { .. }
            | FromEditor::Shown { .. }
            | FromEditor::Gesture { .. }
            | FromEditor::Break
            | FromEditor::Replace(_)
            | FromEditor::EditToward { .. }) => {
                self.content_operations.borrow_mut().push((block, message));
            }
            message @ (FromEditor::Read { .. }
            | FromEditor::PutPart { .. }
            | FromEditor::Append { .. }
            | FromEditor::ReadLog { .. }
            | FromEditor::LetGoRefused { .. }
            | FromEditor::FollowLacking
            | FromEditor::DismissLacking(_)) => {
                self.content_operations.borrow_mut().push((block, message));
                self.waker.wake();
            }
        }
    }

    /// Edits this instance's own block by what differs between `base` and `wanted`, two stored
    /// forms (`FromEditor::EditToward`): the type makes it its own operations, so
    /// undo and sync take it as any edit.
    /// Answers the id the replica's answer comes back with (`edited_toward`).
    pub fn edit_content_toward(&self, base: Vec<u8>, wanted: Vec<u8>) -> u64 {
        let id = self.edits_toward.borrow_mut().next();
        self.send_to_replica(None, FromEditor::EditToward { id, base, wanted });
        self.waker.wake();
        id
    }

    pub fn operate_content(&self, operation: Vec<u8>) {
        self.send_to_replica(
            None,
            FromEditor::Operate {
                gesture: None,
                operation,
            },
        );
    }

    pub fn take_content_operations(&self) -> Vec<Vec<u8>> {
        self.take_operations_where(None)
    }

    pub fn take_content_operations_of(&self, block: Uuid) -> Vec<Vec<u8>> {
        self.take_operations_where(Some(block))
    }

    fn take_operations_where(&self, block: Option<Uuid>) -> Vec<Vec<u8>> {
        let mut held = self.content_operations.borrow_mut();
        let (taken, kept) = std::mem::take(&mut *held)
            .into_iter()
            .partition::<Vec<_>, _>(|(target, _)| *target == block);
        *held = kept;
        taken
            .into_iter()
            .filter_map(|(_, outgoing)| match outgoing {
                FromEditor::Operate { operation, .. } => Some(operation),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn take_outgoing(
        &self,
        mut send: impl FnMut(Option<Uuid>, FromEditor) -> Option<FromEditor>,
    ) {
        let resends = std::mem::take(&mut *self.resend_requests.borrow_mut());
        let operations = std::mem::take(&mut *self.content_operations.borrow_mut());
        let shown = std::mem::take(&mut *self.shown.borrow_mut());
        let sent = std::mem::take(&mut self.peer_messages.borrow_mut().sent);
        let outgoing = resends
            .into_iter()
            .map(|block| (block, FromEditor::Resend))
            .chain(operations)
            .chain(shown.into_iter().map(|shown| {
                let message = FromEditor::ShowPresence {
                    kind: shown.kind,
                    value: shown.value,
                };
                (shown.block, message)
            }))
            .chain(sent.into_iter().map(|sent| {
                let message = FromEditor::SendToPeers {
                    to: sent.to,
                    channel: sent.channel,
                    payload: sent.payload,
                };
                (sent.block, message)
            }));
        for (block, message) in outgoing {
            if let Some(kept) = send(block, message) {
                self.keep_outgoing(block, kept);
            }
        }
    }

    fn keep_outgoing(&self, block: Option<Uuid>, message: FromEditor) {
        match message {
            FromEditor::Resend => {
                let mut requests = self.resend_requests.borrow_mut();
                if !requests.contains(&block) {
                    requests.push(block);
                }
            }
            FromEditor::ShowPresence { kind, value } => {
                let mut shown = self.shown.borrow_mut();
                shown.retain(|held| held.block != block || held.kind != kind);
                shown.push(ShownPresence { block, kind, value });
            }
            FromEditor::SendToPeers {
                to,
                channel,
                payload,
            } => self.peer_messages.borrow_mut().sent.push(SentToPeers {
                block,
                to,
                channel,
                payload,
            }),
            message => self.content_operations.borrow_mut().push((block, message)),
        }
    }

    pub fn request_content_resend(&self, block: Option<Uuid>) {
        let mut requests = self.resend_requests.borrow_mut();
        if !requests.contains(&block) {
            requests.push(block);
        }
        drop(requests);
        self.waker.wake();
    }

    #[cfg(test)]
    pub(crate) fn take_content_resend_requests(&self) -> Vec<Option<Uuid>> {
        std::mem::take(&mut self.resend_requests.borrow_mut())
    }

    pub fn watch_content(&self, block: Uuid, content_type: Uuid) {
        self.watched_content
            .borrow_mut()
            .insert(block, content_type);
    }

    /// The projection of `block` (none for the instance's own): the one an editor of this
    /// instance holds already, or a new one. A block is projected once, as one content type,
    /// since its projection takes all of its updates: none when it is held as another (block
    /// data can name a block of another type). The
    /// instance's own block is not shared here: the editors that show it share their whole
    /// cache (`EditorCore::scaled`), and one made for another block must not take it over.
    pub(crate) fn projection<C>(&self, block: Option<Uuid>) -> Option<crate::LiveContent<C>>
    where
        C: be_block_content::LiveEdit + Clone + Default + 'static,
    {
        let Some(id) = block else {
            return Some(crate::LiveContent::new(self.clone(), None));
        };
        let held = self
            .projections
            .borrow()
            .get(&id)
            .and_then(crate::LiveContent::<C>::upgrade);
        match held {
            Some(Ok(live)) => return Some(live),
            Some(Err(())) => return None,
            None => {}
        }
        let live = crate::LiveContent::new(self.clone(), block);
        self.projections.borrow_mut().insert(id, live.hold());
        Some(live)
    }

    /// Lets go of `block`'s projection once nothing holds it.
    pub(crate) fn forget_projection(&self, block: Uuid) {
        let mut projections = self.projections.borrow_mut();
        if projections
            .get(&block)
            .is_some_and(|held| held.strong_count() == 0)
        {
            projections.remove(&block);
        }
    }

    pub fn seed_content<C: be_block_content::BlockContent>(&self, block: Uuid, content: &C) {
        self.write_content(block, content, false);
    }

    pub fn replace_content<C: be_block_content::BlockContent>(&self, block: Uuid, content: &C) {
        self.write_content(block, content, true);
    }

    /// Replaces `block`'s content with `bytes`, encoded content of `content_type`, as
    /// `replace_content` does with content it encodes.
    pub fn replace_bytes(&self, block: Uuid, content_type: Uuid, bytes: Vec<u8>) {
        self.seed_bytes(block, content_type, bytes, true);
    }

    fn write_content<C: be_block_content::BlockContent>(
        &self,
        block: Uuid,
        content: &C,
        replace: bool,
    ) {
        self.seed_bytes(block, C::CONTENT_TYPE, content.encode(), replace);
    }

    pub(crate) fn seed_bytes(
        &self,
        block: Uuid,
        content_type: Uuid,
        bytes: Vec<u8>,
        replace: bool,
    ) {
        self.seeded.borrow_mut().push(SeededContent {
            block,
            content_type,
            bytes,
            replace,
        });
        self.waker.wake();
    }

    pub fn show_presence(&self, block: Option<Uuid>, kind: Uuid, value: Option<Vec<u8>>) {
        let mut shown = self.shown.borrow_mut();
        shown.retain(|held| held.block != block || held.kind != kind);
        shown.push(ShownPresence { block, kind, value });
        self.waker.wake();
    }

    pub fn take_shown_presence(&self) -> Vec<ShownPresence> {
        std::mem::take(&mut self.shown.borrow_mut())
    }

    pub fn set_peers(&self, block: Option<Uuid>, peers: Vec<PeerPresence>) {
        let revision = self.next_peers.get() + 1;
        self.next_peers.set(revision);
        self.peers.borrow_mut().insert(block, (revision, peers));
        self.push(Pushed::Peers);
        self.waker.wake();
    }

    pub fn peers_since(&self, block: Option<Uuid>, seen: u64) -> Option<(u64, Vec<PeerPresence>)> {
        let peers = self.peers.borrow();
        let (revision, held) = peers.get(&block)?;
        (*revision != seen).then(|| (*revision, held.clone()))
    }

    pub fn send_to_peers(
        &self,
        block: Option<Uuid>,
        to: Option<u64>,
        channel: Uuid,
        payload: Vec<u8>,
    ) {
        self.peer_messages.borrow_mut().sent.push(SentToPeers {
            block,
            to,
            channel,
            payload,
        });
        self.waker.wake();
    }

    pub fn take_sent_to_peers(&self) -> Vec<SentToPeers> {
        std::mem::take(&mut self.peer_messages.borrow_mut().sent)
    }

    pub fn push_peer_messages(&self, block: Option<Uuid>, messages: Vec<PeerMessage>) {
        if messages.is_empty() {
            return;
        }
        {
            let mut held = self.peer_messages.borrow_mut();
            for message in messages {
                held.count += 1;
                let sequence = held.count;
                let queue = held.received.entry(block).or_default();
                queue.push_back((sequence, message));
                if queue.len() > PEER_MESSAGE_LIMIT {
                    queue.pop_front();
                }
            }
        }
        self.push(Pushed::PeerMessages);
        self.waker.wake();
    }

    pub fn peer_messages_seen(&self) -> u64 {
        self.peer_messages.borrow().count
    }

    pub fn peer_messages_since(&self, block: Option<Uuid>, seen: u64) -> Vec<(u64, PeerMessage)> {
        self.peer_messages
            .borrow()
            .received
            .get(&block)
            .map(|queue| {
                queue
                    .iter()
                    .filter(|(sequence, _)| *sequence > seen)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn take_seeded_content(&self) -> Vec<SeededContent> {
        std::mem::take(&mut self.seeded.borrow_mut())
    }

    pub fn watched_content(&self) -> Vec<(Uuid, Uuid)> {
        self.watched_content
            .borrow()
            .iter()
            .map(|(block, content_type)| (*block, *content_type))
            .collect()
    }

    pub(crate) fn take_content_watch(&self) -> Option<Vec<(Uuid, Uuid)>> {
        let watched = self.watched_content.borrow().clone();
        let mut reported = self.reported_content.borrow_mut();
        if reported.as_ref() == Some(&watched) {
            return None;
        }
        *reported = Some(watched.clone());
        Some(watched.into_iter().collect())
    }

    pub fn client_id(&self) -> Uuid {
        self.client_id.get()
    }

    pub fn view_block(&self) -> Option<Uuid> {
        self.view_block.get()
    }

    pub fn set_view_block(&self, view_block: Option<Uuid>) {
        self.view_block.set(view_block);
    }

    pub fn view(&self) -> Option<Rect> {
        self.read();
        self.framed_view().map(|view| view.rect)
    }

    pub fn view_scale(&self) -> Option<f32> {
        self.read();
        self.framed_view().map(|view| view.scale)
    }

    fn framed_view(&self) -> Option<View> {
        let shown = self.showing.get().map(|shown| shown.placement);
        matches!(
            shown,
            None | Some(
                ViewPlacement::Parent(ParentView::Main)
                    | ViewPlacement::Host(HostView::Display(_))
                    | ViewPlacement::Dock
            )
        )
        .then(|| self.view.get())
        .flatten()
    }

    pub fn pan_view(&self, delta: Vec2) {
        self.tell(ShellMessage::ChangeView(ViewChange::Pan(delta)));
    }

    pub fn zoom_view(&self, factor: f32, anchor: Option<Pos2>) {
        self.tell(ShellMessage::ChangeView(ViewChange::Zoom {
            factor,
            anchor,
        }));
    }

    pub fn keep_fitted(&self, area: Option<FitArea>) {
        self.tell(ShellMessage::ChangeView(ViewChange::KeepFitted(area)));
    }

    pub fn fit_view(&self) {
        self.tell(ShellMessage::ChangeView(ViewChange::Fit));
    }

    pub fn pan_drag_view(&self) {
        self.tell(ShellMessage::ChangeView(ViewChange::PanDrag));
    }

    /// The block dragged over the editor, positioned in the view it is over. The host offers
    /// a block only to the view holding the editor's content (its main view, or the dock view
    /// given its frame), so this is that view's, whichever view asks: a docked editor steps
    /// its bars' views too. At most one view holds a drag: the session sets it for the view
    /// the drag is over and clears it when it moves on or ends.
    pub fn drag(&self) -> Option<BlockDrag> {
        self.read();
        self.drops
            .borrow()
            .values()
            .find_map(|drops| match drops.dragged {
                Some(Dragged::Block(drag)) => Some(drag),
                _ => None,
            })
    }

    /// Files dragged over any of the editor's views, as a block dragged over one is
    /// (`drag`): a view a dock shows its content in (a tab's body) hears them as its main view
    /// would.
    pub fn files(&self) -> Option<FileDrop> {
        self.read();
        self.drops
            .borrow()
            .values()
            .find_map(|drops| match &drops.dragged {
                Some(Dragged::Files(drop)) => Some(drop.clone()),
                _ => None,
            })
    }

    fn shown_view(&self) -> Option<ViewId> {
        self.showing.get().map(|shown| shown.id)
    }

    pub fn accept_drag(&self, accepted: bool) {
        self.tell_latest(ShellMessage::DragAccepted(accepted));
    }

    pub(crate) fn set_instance(&self, instance: EditorInstanceId) {
        self.instance.set(Some(instance));
    }

    pub fn instance(&self) -> Option<EditorInstanceId> {
        self.instance.get()
    }

    pub fn then<T: 'static>(
        &self,
        asked: impl std::future::Future<Output = Option<T>> + 'static,
        answered: impl FnOnce(T) + 'static,
    ) -> Task {
        let host = self.clone();
        let task = crate::asked::spawn(async move {
            if let Some(answer) = asked.await {
                answered(answer);
                host.changed();
            }
        });
        let mut tasks = self.tasks.borrow_mut();
        tasks.retain(|task| !task.is_finished());
        tasks.push(task.clone());
        task
    }

    pub(crate) fn cancel_tasks(&self) {
        for task in std::mem::take(&mut *self.tasks.borrow_mut()) {
            task.cancel();
        }
    }

    fn ask<R>(&self, ask: impl FnOnce() -> R) -> R {
        let instance = self.instance.get();
        if instance.is_some() {
            crate::link::send_graph(instance, self);
        }
        asking(instance, ask)
    }

    /// The block's revisions, whole or what changed after `since` (`revisions-page`).
    pub fn list_revisions(
        &self,
        block: Uuid,
        since: Option<u64>,
    ) -> Asked<Result<RevisionsPage, Failure>> {
        Asked::of(self.ask(|| host_services::list_revisions(block.into_bytes(), since)))
    }

    /// A temporary block showing `commit`, for a separate read-only editor. The host isolates
    /// it from live updates and rejects edits from it and its nested editors (which show their
    /// blocks' current content). It stays open while the `RevisionPreview` is held.
    pub fn preview_revision(
        &self,
        block: Uuid,
        commit: [u8; 32],
    ) -> Asked<Result<RevisionPreview, Failure>> {
        let held = self.ask(|| host_services::RevisionPreview::new(block.into_bytes(), commit));
        let opened = held.opened();
        Asked::from_future(async move {
            match opened.await {
                Ok(Ok(block)) => Some(Ok(RevisionPreview {
                    block: Uuid::from_bytes(block),
                    _held: held,
                })),
                Ok(Err(failure)) => Some(Err(failure)),
                // Canceled means the editor or the app is going away (the host ended the wait
                // or the resource with it): no one is left to tell, so the ask answers nothing,
                // as `Asked` does for every canceled call.
                Err(OpError::Canceled) => None,
                Err(error) => Some(Err(Failure::from(error))),
            }
        })
    }

    pub fn restore_revision(&self, block: Uuid, commit: [u8; 32]) -> Asked<Result<(), Failure>> {
        Asked::of(self.ask(|| host_services::restore_revision(block.into_bytes(), commit)))
    }

    pub fn pick_file(&self, filter: FileFilter) -> Asked<FilePick> {
        Asked::of(self.ask(|| host_services::pick_file(filter)))
    }

    pub fn save_file(&self, file: SavedFile) -> Asked<FileSave> {
        Asked::of(self.ask(|| host_services::save_file(file)))
    }

    pub fn export_block(&self, block_id: Uuid) -> Asked<FileSave> {
        Asked::of(self.ask(|| host_services::export_block(block_id.into_bytes())))
    }

    pub fn read_plain_file(&self, block_id: Uuid) -> Asked<Result<SavedFile, Failure>> {
        Asked::of(self.ask(|| host_services::read_plain_file(block_id.into_bytes())))
    }

    /// `content`, of `block_type`, as the plain file its type writes it as, named after `name`
    /// unless the file names itself: what `read_plain_file` reads for a block holding it.
    pub fn file_of_content(
        &self,
        block_type: Uuid,
        content: Vec<u8>,
        name: String,
    ) -> Asked<Result<SavedFile, Failure>> {
        Asked::of(
            self.ask(|| host_services::file_of_content(block_type.into_bytes(), content, name)),
        )
    }

    pub fn import_blocks(
        &self,
        parent: BlockParent,
    ) -> Asked<Result<Option<(Uuid, Uuid)>, Failure>> {
        Asked::of(self.ask(|| host_services::import_blocks(parent.encode()))).map(|imported| {
            imported.map(|imported| {
                imported.map(|imported| {
                    (
                        Uuid::from_bytes(imported.block_id),
                        Uuid::from_bytes(imported.block_type),
                    )
                })
            })
        })
    }

    /// Records a cut of references to `blocks` held in `holder`, when the
    /// editor may change `holder`: the first paste of a block whose parent
    /// `holder` was moves it, and of any other answers `cut_from`. With no
    /// `blocks` it forgets every cut, whatever `holder` is.
    pub fn cut_blocks(&self, blocks: &[Uuid], holder: Uuid) {
        let blocks = blocks.iter().map(|block| block.into_bytes()).collect();
        self.ask(|| host_services::cut_blocks(blocks, holder.into_bytes()).detach());
    }

    /// Pastes `be3/blocks` into `parent`: the blocks the editor may view, or
    /// none when the paste failed, which is reported to the host
    /// (`report_failure`). The first paste after a cut moves a block cut from
    /// its parent here (`moved`), or names where a reference to it was cut
    /// from (`cut_from`); otherwise the editor adds a reference.
    pub fn paste_blocks(&self, blocks: &[Uuid], parent: BlockParent) -> Asked<Vec<Pasted>> {
        let blocks = blocks.iter().map(|block| block.into_bytes()).collect();
        let host = self.clone();
        Asked::of(self.ask(|| host_services::paste_blocks(blocks, parent.encode()))).map(
            move |pasted| {
                pasted
                    .unwrap_or_else(|failure| {
                        host.report_failure(format!("The blocks could not be pasted. {failure}"));
                        Vec::new()
                    })
                    .into_iter()
                    .map(|pasted| Pasted {
                        block: Uuid::from_bytes(pasted.block_id),
                        block_type: Uuid::from_bytes(pasted.block_type),
                        moved: pasted.moved,
                        cut_from: pasted.cut_from.map(Uuid::from_bytes),
                    })
                    .collect()
            },
        )
    }

    pub fn copy_blocks(
        &self,
        source: Uuid,
        parent: BlockParent,
    ) -> Asked<Result<Option<(Uuid, Uuid)>, Failure>> {
        Asked::of(self.ask(|| host_services::copy_blocks(source.into_bytes(), parent.encode())))
            .map(|copied| {
                copied.map(|copied| {
                    copied.map(|copied| {
                        (
                            Uuid::from_bytes(copied.block_id),
                            Uuid::from_bytes(copied.block_type),
                        )
                    })
                })
            })
    }

    pub fn list_access(&self, block_id: Uuid) -> Asked<Result<AccessListing, Failure>> {
        Asked::of(self.ask(|| host_services::list_access(block_id.into_bytes())))
    }

    /// The share links open on `block_id` ("anyone with the link"), for its managers.
    pub fn share_links(&self, block_id: Uuid) -> Asked<Result<Vec<ShareLink>, Failure>> {
        Asked::of(self.ask(|| host_services::list_share_links(block_id.into_bytes())))
    }

    /// Makes a share link on `block_id` granting `access` to whoever `admits` lets open it, and
    /// answers the link to send.
    pub fn make_share_link(
        &self,
        block_id: Uuid,
        access: AccessLevel,
        admits: LinkAdmits,
    ) -> Asked<Result<String, Failure>> {
        Asked::of(
            self.ask(|| host_services::make_share_link(block_id.into_bytes(), access, admits)),
        )
    }

    /// Revokes the share link `link` (a `ShareLink::id`) on `block_id`.
    pub fn revoke_share_link(&self, block_id: Uuid, link: &str) -> Asked<Result<(), Failure>> {
        let link = link.to_owned();
        Asked::of(
            self.ask(move || host_services::revoke_share_link(block_id.into_bytes(), link.clone())),
        )
    }

    pub fn contact_link(
        &self,
        block_id: Uuid,
        access: AccessLevel,
    ) -> Asked<Result<String, Failure>> {
        Asked::of(self.ask(|| host_services::make_contact_link(block_id.into_bytes(), access)))
    }

    /// Makes an agent named `name` that reaches `block_id` and the blocks under it with Edit,
    /// and nothing else, for a program hosting the block on a machine trusted less than the
    /// person's devices. Needs Manage on the block, and the manifest's `block_agents`.
    pub fn create_block_agent(
        &self,
        block_id: Uuid,
        name: impl Into<String>,
    ) -> Asked<Result<BlockAgent, Failure>> {
        let name = name.into();
        Asked::of(self.ask(|| host_services::create_block_agent(block_id.into_bytes(), name)))
    }

    /// A new token for an agent `create_block_agent` made; every older one stops signing in.
    pub fn rotate_agent_token(&self, agent: Uuid) -> Asked<Result<String, Failure>> {
        Asked::of(self.ask(|| host_services::rotate_agent_token(agent.into_bytes())))
    }

    /// Deletes an agent `create_block_agent` made.
    pub fn remove_agent(&self, agent: Uuid) -> Asked<Result<(), Failure>> {
        Asked::of(self.ask(|| host_services::remove_agent(agent.into_bytes())))
    }

    /// Where to get `be` of the host's own build for a Linux machine of `arch` (`x86_64` or
    /// `arm64`): a download to check against its SHA-256, or a development build's bytes.
    /// Needs the manifest's `block_agents`.
    pub fn terminal_host_binary(
        &self,
        arch: impl Into<String>,
    ) -> Asked<Result<TerminalHostBe, Failure>> {
        let arch = arch.into();
        Asked::of(self.ask(|| host_services::terminal_host_binary(arch)))
    }

    /// The `build-info.json` a `be` of the host's own build carries, to compare with the one a
    /// machine runs. Needs the manifest's `block_agents`.
    pub fn terminal_host_build(&self) -> Asked<Result<String, Failure>> {
        Asked::of(self.ask(host_services::terminal_host_build))
    }

    /// Fails with the message to show where the person shared when the server could not take
    /// it (offline, it needs the server).
    pub fn set_access(
        &self,
        block_id: Uuid,
        account: Uuid,
        access: AccessLevel,
    ) -> Asked<Result<(), Failure>> {
        Asked::of(
            self.ask(|| {
                host_services::set_access(block_id.into_bytes(), account.into_bytes(), access)
            }),
        )
    }

    /// Offers ownership of `block_id` to `account`, or withdraws the offer when `account` is the
    /// signed-in one (`host-services.transfer-ownership`). Fails as `set_access` does.
    pub fn transfer_ownership(&self, block_id: Uuid, account: Uuid) -> Asked<Result<(), Failure>> {
        Asked::of(
            self.ask(|| {
                host_services::transfer_ownership(block_id.into_bytes(), account.into_bytes())
            }),
        )
    }

    /// Accepts ownership of `block_id`, offered to the signed-in account
    /// (`host-services.accept-ownership`). Fails as `set_access` does.
    pub fn accept_ownership(&self, block_id: Uuid) -> Asked<Result<(), Failure>> {
        Asked::of(self.ask(|| host_services::accept_ownership(block_id.into_bytes())))
    }

    /// Sets how the signed-in account is notified about `block_id`; `MutesWatch` follows
    /// every block's.
    pub fn set_mute(&self, block_id: Uuid, mode: NotifyMode) -> Asked<Result<(), Failure>> {
        Asked::of(self.ask(|| host_services::set_mute(block_id.into_bytes(), mode)))
    }

    /// Turns pushes to this device on or off; `PushDeviceWatch` follows it. Call it from a
    /// press, since turning them on asks for the person's permission.
    pub fn set_push_device(&self, on: bool) -> Asked<Result<(), Failure>> {
        Asked::of(self.ask(|| host_services::set_push_device(on)))
    }

    /// Tells the host the shell lays out as on a phone, or no longer does: every frame's
    /// `FrameSpec::phone` follows it. Only the shell's is heard.
    pub fn set_phone_layout(&self, on: bool) -> Asked<Result<(), Failure>> {
        Asked::of(self.ask(|| host_services::set_phone_layout(on)))
    }

    pub fn load_audio(&self, media_type: impl Into<String>, bytes: Vec<u8>) {
        self.command_audio(AudioCommand::Load(AudioSource {
            media_type: media_type.into(),
            bytes,
        }));
    }

    pub fn play_audio(&self) {
        self.command_audio(AudioCommand::Toggle);
    }

    pub fn reset_audio(&self) {
        self.command_audio(AudioCommand::Reset);
    }

    fn command_audio(&self, command: AudioCommand) {
        self.plays_audio.set(true);
        self.tell(ShellMessage::PlayAudio(command));
    }

    /// Whether the editor ever played audio, so its status is worth watching.
    pub(crate) fn plays_audio(&self) -> bool {
        self.plays_audio.get()
    }

    pub fn audio(&self) -> AudioStatus {
        self.audio_status.borrow().clone()
    }

    pub fn set_audio(&self, status: AudioStatus) {
        *self.audio_status.borrow_mut() = status;
        self.push(Pushed::Audio);
    }

    /// Sends `request` through the host, the app's only network on any platform, and answers
    /// with the response's status and headers once they arrive; the body follows as it
    /// arrives, with no limit on its length (`Response::chunk`, `bytes`, `json`). The host
    /// refuses an `http://` URL, or one whose host name the manifest's `network` does not
    /// list (`"*"` lists every one), and adds no credentials: a token is the app's own
    /// (`Request::bearer`). Canceling, or dropping the response, aborts the request.
    pub fn fetch(&self, request: Request) -> Asked<Result<Response, Failure>> {
        let fetch = self.ask(|| network::Fetch::new(request));
        let head = fetch.response();
        Asked::from_future(async move {
            match head.await {
                Ok(Ok(head)) => Some(Ok(Response::new(head, fetch))),
                Ok(Err(failure)) => Some(Err(failure)),
                // Canceled means the editor or the app is going away (the host ended the wait
                // or the resource with it): no one is left to tell, so the ask answers nothing,
                // as `Asked` does for every canceled call.
                Err(OpError::Canceled) => None,
                Err(error) => Some(Err(Failure::from(error))),
            }
        })
    }

    /// Opens `url`, an `http://` or `https://` link, in the system's browser or a new tab on
    /// the web. Where the browser blocks the tab, the host shows the link for the person to
    /// press instead, and still answers that it opened.
    pub fn open_url(&self, url: impl Into<String>) -> Asked<Result<(), Failure>> {
        let url = url.into();
        Asked::of(self.ask(|| network::open_url(url)))
    }

    pub fn list_data(&self) -> Asked<Result<Vec<String>, Failure>> {
        Asked::of(self.ask(host_services::list_data))
    }

    /// A file the app was staged with (its `app()`'s `data`, under `data/<app id>/`); an
    /// app has no file system of its own.
    pub fn read_data(&self, path: impl Into<String>) -> Asked<Result<Vec<u8>, Failure>> {
        let path = path.into();
        Asked::of(self.ask(|| host_services::read_data(path)))
    }

    /// No host shows web views yet: be-host answers every open with a failure, which the
    /// editor shows in the view's place.
    pub fn open_web_view(&self, web_view: WebViewId, url: impl Into<String>) {
        self.command_web_view(web_view, WebViewCommand::Open(url.into()));
    }

    pub fn load_web_view(&self, web_view: WebViewId, url: impl Into<String>) {
        self.command_web_view(web_view, WebViewCommand::Load(url.into()));
    }

    pub fn reload_web_view(&self, web_view: WebViewId) {
        self.command_web_view(web_view, WebViewCommand::Reload);
    }

    pub fn close_web_view(&self, web_view: WebViewId) {
        self.command_web_view(web_view, WebViewCommand::Close);
    }

    pub fn focus_host(&self, web_view: WebViewId) {
        self.command_web_view(web_view, WebViewCommand::FocusHost);
    }

    fn command_web_view(&self, web_view: WebViewId, command: WebViewCommand) {
        self.web_view_commands
            .borrow_mut()
            .push((web_view, command));
    }

    pub fn take_web_view_events(&self, web_view: WebViewId) -> Vec<WebViewEvent> {
        let mut events = self.web_view_events.borrow_mut();
        let (taken, kept) = std::mem::take(&mut *events)
            .into_iter()
            .partition(|(id, _)| *id == web_view);
        *events = kept;
        taken.into_iter().map(|(_, event)| event).collect()
    }

    pub fn take_web_view_commands(&self) -> Vec<(WebViewId, WebViewCommand)> {
        std::mem::take(&mut self.web_view_commands.borrow_mut())
    }

    pub fn push_web_view_event(&self, web_view: WebViewId, event: WebViewEvent) {
        self.web_view_events.borrow_mut().push((web_view, event));
        self.push(Pushed::WebView);
    }

    pub fn request_frame_in(&self, delay: Duration) {
        let mut next = self.next_frame.borrow_mut();
        let held = next.entry(self.shown_view()).or_insert(delay);
        *held = (*held).min(delay);
    }

    pub fn take_frame_request(&self, view: ViewId) -> Option<Duration> {
        let mut next = self.next_frame.borrow_mut();
        let own = next.remove(&Some(view));
        let any = next.remove(&None);
        own.into_iter().chain(any).min()
    }

    pub fn chrome_shown(&self) -> bool {
        self.read();
        self.chrome.get().unwrap_or(true)
    }

    pub fn placed_content(&self) -> Option<Rect> {
        self.read();
        self.placed_content.get()
    }

    pub fn set_placed_content(&self, placed: Option<Rect>) {
        if self.placed_content.replace(placed) != placed {
            self.changed();
        }
    }

    pub fn set_chrome_shown(&self, chrome: bool) {
        if self.chrome.replace(Some(chrome)) != Some(chrome) {
            self.changed();
        }
    }

    /// Copies `items`, richest first. An item without data is rendered by
    /// `render` when a paste asks for it, until the editor copies again.
    pub fn copy(&self, items: Vec<OfferedClipItem>, render: ClipRender) {
        let serial = self.next_copy.get() + 1;
        self.next_copy.set(serial);
        *self.held_clip.borrow_mut() = Some((serial, render));
        self.tell(ShellMessage::Copy(ClipOffer { serial, items }));
    }

    /// Renders representation `format` of copy `serial`, answering `None`
    /// once the editor copied again.
    pub fn render_clip(
        &self,
        serial: u64,
        format: &str,
        answer: Box<dyn FnOnce(Option<be_sdk_api::clipboard::ClipBody>)>,
    ) {
        let render = match &*self.held_clip.borrow() {
            Some((held, render)) if *held == serial => render.clone(),
            _ => return answer(None),
        };
        render(format, answer);
    }

    pub fn request_paste(&self) {
        self.tell_latest(ShellMessage::Paste);
    }

    pub fn join_module(&self, module: &crate::Module) {
        *self.module.borrow_mut() = module.downgrade();
    }

    pub fn module(&self) -> Option<crate::Module> {
        self.module
            .borrow()
            .upgrade()
            .map(crate::Module::from_state)
    }

    pub fn handle_views(&self, handler: Box<dyn crate::ViewHandler>) {
        self.module()
            .expect("an editor host belongs to a module before a handler registers")
            .handle(handler);
    }

    pub fn handles_views(&self) -> bool {
        self.module().is_some_and(|module| module.handles())
    }

    pub fn settings_draft(&self) -> Option<crate::SettingsDraft> {
        self.settings_draft.borrow().clone()
    }

    pub fn set_settings_draft(&self, draft: Vec<u8>) {
        if let Some(open) = self.settings_draft.borrow_mut().as_mut() {
            open.draft = draft;
        }
    }

    pub(crate) fn open_settings_draft(&self, draft: Option<crate::SettingsDraft>) {
        *self.settings_draft.borrow_mut() = draft;
    }

    pub(crate) fn close_settings_draft(&self) -> Option<Vec<u8>> {
        self.settings_draft
            .borrow_mut()
            .take()
            .map(|settings| settings.draft)
    }

    pub fn leave_frame(&self) {
        self.tell(ShellMessage::LeaveFrame);
    }

    /// Tells the person that something they asked for failed: `message` says what and why,
    /// for them to read. The host shows it as it shows its own failures, so the editor draws
    /// nothing and keeps no error of its own.
    pub fn report_failure(&self, message: impl Into<String>) {
        self.tell(ShellMessage::ReportFailure(message.into()));
        self.changed();
    }

    /// Asks the host to show the details of what the editor shows.
    pub fn show_details(&self) {
        self.tell(ShellMessage::Details);
        self.changed();
    }

    pub fn set_menu(&self, view: ViewId, entries: Vec<MenuEntry>) {
        let mut menus = self.menus.borrow_mut();
        if menus
            .get(&view)
            .map_or(entries.is_empty(), |held| *held == entries)
        {
            return;
        }
        match entries.is_empty() {
            true => menus.remove(&view),
            false => menus.insert(view, entries),
        };
        drop(menus);
        self.changed();
    }

    pub(crate) fn menus(&self) -> std::collections::BTreeMap<ViewId, Vec<MenuEntry>> {
        self.menus.borrow().clone()
    }

    pub fn frame_anchor(&self) -> Option<Rect> {
        self.read();
        self.frame_anchor.get()
    }

    pub(crate) fn set_frame_anchor(&self, anchor: Option<Rect>) {
        if self.spec_anchor.replace(Some(anchor)) == Some(anchor) {
            return;
        }
        if self.frame_anchor.replace(anchor) != anchor {
            self.changed();
        }
    }

    pub(crate) fn push_menu_pick(&self, view: ViewId, id: String, anchor: Option<Rect>) {
        if let Some(anchor) = anchor
            && self.frame_anchor.replace(Some(anchor)) != Some(anchor)
        {
            self.changed();
        }
        self.menu_picks.borrow_mut().push((view, id));
        match view.is_main() {
            true => self.changed(),
            false => self.push(Pushed::Docks),
        }
    }

    pub fn take_menu_picks(&self, view: ViewId) -> Vec<String> {
        let mut taken = Vec::new();
        self.menu_picks.borrow_mut().retain(|(held, id)| {
            let here = *held == view;
            if here {
                taken.push(id.clone());
            }
            !here
        });
        taken
    }

    pub fn take_view_menu_picks(&self) -> Vec<(ViewId, String)> {
        let mut taken = Vec::new();
        self.menu_picks.borrow_mut().retain(|(held, id)| {
            let here = !held.is_main();
            if here {
                taken.push((*held, id.clone()));
            }
            !here
        });
        taken
    }

    pub fn pick_child_menu(&self, child: ChildId, id: String) {
        let anchor = self.child_anchors.borrow().get(&child).copied();
        self.tell(ShellMessage::ChildMenuPick(ChildMenuChoice {
            child,
            id,
            anchor,
        }));
        self.changed();
    }

    /// Where, in host coordinates, the children the editor placed are, for the
    /// anchor of a pick from a child's menu.
    pub(crate) fn set_child_anchors(&self, anchors: HashMap<ChildId, Rect>) {
        *self.child_anchors.borrow_mut() = anchors;
    }

    pub fn presenting(&self) -> bool {
        self.read();
        self.presenting.get()
    }

    /// What the replica answered of the latest edits sent toward a state edited by hand
    /// (`edit_content_toward`), by their ids: taken, or refused and why.
    pub fn edited_toward(&self) -> std::collections::BTreeMap<u64, Result<(), String>> {
        self.read();
        self.edits_toward.borrow().answers.clone()
    }

    pub fn present(&self, presenting: bool) {
        if self.presenting.get() == presenting {
            return;
        }
        self.tell(ShellMessage::Present(presenting));
    }

    pub fn occlude(&self, rect: Rect) {
        let view = self.shown_view().unwrap_or(ViewId::MAIN);
        let mut children = self.children.borrow_mut();
        let placing = children.placing.entry(view).or_default();
        let after = placing.placements.len() as u32;
        placing.occluders.push(Occluder { after, rect });
    }

    pub fn place_child(
        &self,
        content: ChildContent,
        rect: Rect,
        clip: Rect,
        mode: ChildMode,
        layer: ChildLayer,
        own_frame: bool,
        top_bar: TopBar,
        rotation: f32,
        opacity: f32,
        corner_radius: f32,
        intrinsic: Option<Vec2>,
        fit: Option<Vec2>,
        follows_view: bool,
        dialog: Option<DialogFrame>,
        dock_tab: Option<u64>,
        docks: bool,
        anchor: Option<Rect>,
        fullscreen: bool,
        keyboard_ask: u64,
    ) -> ChildId {
        let view = self.shown_view().unwrap_or(ViewId::MAIN);
        let placed = rect;
        let clip = clip
            .intersect(be_lib_geometry::Rotation::new(placed.center(), rotation).bounds(placed));
        let docks = dock_tab.filter(|_| docks && matches!(content, ChildContent::Block { .. }));
        if docks.is_some() {
            self.mark_docks_used();
        }
        let mut children = self.children.borrow_mut();
        let child = children.identify(view, dock_tab, Identity::of(&content));
        children
            .placing
            .entry(view)
            .or_default()
            .placements
            .push(ChildPlacement {
                child,
                content,
                rect: placed,
                clip,
                own_frame,
                top_bar,
                corner_radius: corner_radius.max(0.0),
                layer,
                mode,
                intrinsic: intrinsic.map(|size| Vec2 {
                    x: size.x.max(0.0),
                    y: size.y.max(0.0),
                }),
                fit: fit.map(|size| Vec2 {
                    x: size.x.max(0.0),
                    y: size.y.max(0.0),
                }),
                rotation,
                opacity: opacity.clamp(0.0, 1.0),
                follows_view,
                dialog,
                docks,
                anchor,
                fullscreen,
                keyboard_ask,
            });
        child
    }

    pub fn child_status(&self, child: ChildId) -> Option<ChildStatus> {
        self.read();
        self.child_statuses.borrow().get(&child).cloned()
    }

    pub fn handles_dismiss(&self, handles: bool) {
        if self.handles_dismiss.get() == handles {
            return;
        }
        self.handles_dismiss.set(handles);
        self.tell(ShellMessage::HandlesDismiss(handles));
        self.changed();
    }

    pub fn close_dialog(&self, answer: DialogAnswer) {
        self.tell(ShellMessage::CloseDialog(answer));
        self.changed();
    }

    pub fn dismiss_child(&self, child: ChildId) {
        self.tell(ShellMessage::DismissChild(child));
        self.changed();
    }

    /// The person asked to close this child, as closing its tab. The host closes a program
    /// window and does nothing yet for any other child.
    pub fn close_child(&self, child: ChildId) {
        self.tell(ShellMessage::CloseChild(child));
        self.changed();
    }

    pub(crate) fn request_dismiss(&self) {
        self.dismiss_requested.set(true);
        self.changed();
    }

    pub fn take_dismiss_request(&self) -> bool {
        self.dismiss_requested.take()
    }

    pub fn take_opens(&self) -> Vec<OpenRequest> {
        std::mem::take(&mut self.opens.borrow_mut())
    }

    pub(crate) fn set_block_types(&self, catalog: Rc<BlockCatalog>) {
        *self.block_types.borrow_mut() = catalog;
        self.block_types_known.set(true);
        self.push(Pushed::Catalog);
    }

    pub fn set_client_id(&self, client_id: Uuid) {
        self.client_id.set(client_id);
    }

    pub fn set_account_id(&self, account: Uuid) {
        self.account.set(account);
    }

    pub fn account_id(&self) -> Uuid {
        self.account.get()
    }

    pub fn set_organization_id(&self, organization: Uuid) {
        self.organization.set(organization);
    }

    pub fn organization_id(&self) -> Uuid {
        self.organization.get()
    }

    pub fn set_offers_share(&self, offered: bool) {
        self.offers_share.0.set(offered);
    }

    /// Whether the editor offers sharing at all (`opening.offers-share`): Share, and the access
    /// a block is viewed at. False for a local account, which has no server to share through.
    /// Whether a block may be shared is its access, apart from this (guides/apps/host_services.md,
    /// "Offered and permitted").
    pub fn offers_share(&self) -> bool {
        self.offers_share.0.get()
    }

    /// The origin of the web page the host runs in, empty where it is not a web page. On the
    /// web `fetch` is the browser's, so a server answers only if its CORS allows this origin.
    pub fn page_origin(&self) -> String {
        self.page_origin.borrow().clone()
    }

    pub fn set_page_origin(&self, origin: String) {
        *self.page_origin.borrow_mut() = origin;
    }

    pub fn graph(&self) -> crate::graph::BlockGraph {
        crate::graph::BlockGraph {
            graph: Rc::clone(&self.graph),
            waker: self.waker.clone(),
            account: Rc::clone(&self.account),
        }
    }

    pub fn flush_graph(&self) {
        self.read();
        self.graph.flush();
    }

    pub fn defer_graph_changes_unless(&self, ready: impl Fn() -> bool + 'static) {
        self.graph.defer_unless(Rc::new(ready));
    }

    pub fn set_blocks(&self, query: crate::BlockQuery, blocks: Vec<crate::BlockInfo>) {
        self.graph.set_result(query, blocks);
        self.waker.wake();
    }

    pub fn fail_blocks(&self, query: crate::BlockQuery, error: String) {
        self.graph.set_failure(query, error);
        self.waker.wake();
    }

    pub fn watched_blocks(&self) -> Vec<crate::BlockQuery> {
        self.graph.watched()
    }

    pub fn take_graph_commands(&self) -> Vec<crate::GraphCommand> {
        self.graph.take_commands()
    }

    pub fn set_editable(&self, editable: bool) {
        self.editable.set(editable);
        self.changed();
    }

    pub fn set_view(&self, view: Rect, scale: f32) {
        self.view.set(Some(View { rect: view, scale }));
        self.changed();
    }

    pub fn report_content(&self, rect: Rect) {
        let view = self.shown_view().unwrap_or(ViewId::MAIN);
        self.drops.borrow_mut().entry(view).or_default().content = Some(rect);
    }

    pub(crate) fn take_content(&self, view: ViewId) -> Option<Rect> {
        self.drops.borrow_mut().get_mut(&view)?.content.take()
    }

    pub(crate) fn set_drag(&self, view: ViewId, dragged: Option<Dragged>) {
        self.drops.borrow_mut().entry(view).or_default().dragged = dragged;
        self.changed();
    }

    pub fn in_view<R>(&self, view: be_sdk_api::View, within: impl FnOnce() -> R) -> R {
        let held = self.showing.replace(Some(view));
        let done = within();
        self.showing.set(held);
        done
    }

    pub(crate) fn begin_view(&self, view: ViewId) {
        self.children
            .borrow_mut()
            .placing
            .insert(view, Placing::default());
    }

    pub(crate) fn end_view(&self, view: ViewId) -> (Vec<ChildPlacement>, Vec<Occluder>) {
        let hosting = self.hosting_children();
        let mut children = self.children.borrow_mut();
        let placing = children.placing.remove(&view).unwrap_or_default();
        let gone: Vec<ChildKey> = children
            .identities
            .iter()
            .filter(|(key, child)| {
                children.placed_in(key.0, view)
                    && !placing.used.contains(key)
                    && !hosting.contains(child)
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in gone {
            children.identities.remove(&key);
        }
        (placing.placements, placing.occluders)
    }

    pub fn set_child_statuses(&self, statuses: Vec<ChildStatus>) {
        let mut current = self.child_statuses.borrow_mut();
        for status in statuses {
            current.insert(status.child, status);
        }
        drop(current);
        self.changed();
    }

    pub fn retain_child_statuses(&self, live: &HashSet<ChildId>) {
        self.child_statuses
            .borrow_mut()
            .retain(|child, _| live.contains(child));
    }

    pub fn set_presenting(&self, presenting: bool) {
        self.presenting.set(presenting);
        self.changed();
    }

    pub fn take_child_details(&self, child: ChildId) -> bool {
        self.read();
        self.child_details.borrow_mut().remove(&child)
    }

    pub fn take_child_focus(&self, child: ChildId) -> bool {
        self.read();
        self.child_focuses.borrow_mut().remove(&child)
    }

    pub(crate) fn push_child_focus(&self, child: ChildId) {
        self.child_focuses.borrow_mut().insert(child);
        self.changed();
    }

    pub(crate) fn push_child_details(&self, child: ChildId) {
        self.child_details.borrow_mut().insert(child);
        self.changed();
    }

    /// Whether the host draws the command palette (`open-block.host-palette`), so the frame
    /// keeps none of its own and asks for the host's with `open_palette`.
    pub fn host_palette(&self) -> bool {
        self.host_palette.get()
    }

    pub fn set_host_palette(&self, host_palette: bool) {
        self.host_palette.set(host_palette);
    }

    /// Asks the host to open its command palette (`shell-message.open-palette`).
    pub fn open_palette(&self, mode: be_sdk_api::PaletteMode) {
        self.tell(ShellMessage::OpenPalette(mode));
        self.changed();
    }

    pub(crate) fn take_performance(&self) -> Vec<(String, Vec<PerformanceMeasurement>)> {
        let records = std::mem::take(
            &mut *self
                .performance
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );
        let mut groups = std::collections::BTreeMap::<Arc<str>, Vec<PerformanceMeasurement>>::new();
        for record in records {
            groups
                .entry(record.group)
                .or_default()
                .push(record.measurement);
        }
        groups
            .into_iter()
            .map(|(group, measurements)| (group.to_string(), measurements))
            .collect()
    }
}

#[cfg(test)]
mod tests;

/// Why a block asked for as a content type other than the one it is projected as reads failed.
pub(crate) fn another_type(block: Uuid) -> String {
    format!("Block {block} is projected already as another content type")
}

/// How many answers to edits toward a state edited by hand an editor keeps: the latest only, so
/// what it keeps stays small however many it sends.
const EDITS_TOWARD_KEPT: usize = 16;

/// The edits an editor sent toward a state edited by hand, and the replica's latest answers.
#[derive(Default)]
struct EditsToward {
    sent: u64,
    /// Those sent that have no answer yet, the latest only.
    waiting: std::collections::BTreeSet<u64>,
    answers: std::collections::BTreeMap<u64, Result<(), String>>,
}

impl EditsToward {
    fn next(&mut self) -> u64 {
        self.sent += 1;
        self.waiting.insert(self.sent);
        while self.waiting.len() > EDITS_TOWARD_KEPT {
            self.waiting.pop_first();
        }
        self.sent
    }

    /// The replica's answer to `id`, which replaces any it was given before: one that took it
    /// after another could not read the content says it was made.
    fn answered(&mut self, id: u64, result: Result<(), String>) {
        self.waiting.remove(&id);
        self.answers.insert(id, result);
        while self.answers.len() > EDITS_TOWARD_KEPT {
            self.answers.pop_first();
        }
    }

    /// The content will not open (`ToEditor::Failed`): each edit waiting for an answer is
    /// refused with why. Whether any was.
    fn failed(&mut self, reason: &str) -> bool {
        let waiting = std::mem::take(&mut self.waiting);
        for id in &waiting {
            let why = format!("the content cannot be read: {reason}");
            self.answers.insert(*id, Err(why));
        }
        while self.answers.len() > EDITS_TOWARD_KEPT {
            self.answers.pop_first();
        }
        !waiting.is_empty()
    }
}
