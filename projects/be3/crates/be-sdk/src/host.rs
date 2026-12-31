use be_lib_stable_hash::{HashMap, HashSet};
use std::{
    any::{Any, TypeId},
    cell::{Cell, Ref, RefCell},
    rc::Rc,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

use crate::asked::{Task, asking};
use crate::events::{Happened, ShellRequest};
use crate::live::{Subject, Told};
use crate::state::{Counted, Subscription};
use crate::toolkit::DragHeard;
use be_lib_geometry::{Rect, Vec2};
use be_sdk_api::DialogAnswer;
use be_sdk_api::FrameChrome;
use be_sdk_api::blocks::{
    BlockSubject, BlockValue, HistoryRequest, HostingHere, OpenRequest, ShowRequest,
};
use be_sdk_api::host_services::guest as host_services;
use be_sdk_api::shell_types::ShellMessage;
use be_sdk_api::{
    BlockCommand, ChildContent, ChildId, ChildPlacement, ChildStatus, EditorInstanceId,
    EditorState, Failure, Focus, HostPanel, HostView, HostWindowId, Occluder, ParentView,
    PerformanceMeasurement, StoredHead, ViewFrame, ViewId, ViewPlacement, ViewState, Watched,
};
pub use be_sdk_api::{BlockFilter, FileFilter, SavedFile};
use be_sdk_type_guest::editor::{FromEditor, PeerPresence, Snapshot, ToEditor};
use be_sdk_ui::BlockCatalog;
use uuid::Uuid;

#[derive(Clone)]
pub struct HostContent {
    pub content_type: Uuid,
    pub bytes: Vec<u8>,
    pub session: Vec<u8>,
    pub unsettled: Vec<Vec<u8>>,
    pub applied: u64,
}

impl HostContent {
    pub fn of<C: be_block_content::LiveEdit>(content: &C) -> Self {
        Self {
            content_type: C::CONTENT_TYPE,
            bytes: content.encode(),
            session: content.session_state(),
            unsettled: Vec::new(),
            applied: 0,
        }
    }

    pub fn snapshot(self) -> Snapshot {
        Snapshot {
            content_type: self.content_type,
            bytes: self.bytes,
            session: self.session,
            unsettled: self.unsettled.into_iter().map(Into::into).collect(),
            applied: self.applied,
            reloads: 0,
        }
    }
}

pub(crate) type ContentOperation = (Option<Uuid>, FromEditor);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShownPresence {
    pub block: Option<Uuid>,
    pub kind: Uuid,
    pub value: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SentToPeers {
    pub block: Option<Uuid>,
    pub to: Option<u64>,
    pub channel: Uuid,
    pub payload: Vec<u8>,
}

/// A revision preview the host opened (`Editor::preview_revision`): a read-only block
/// showing a block as it was at a commit. Dropping it closes the preview.
pub struct RevisionPreview {
    pub block: Uuid,
    pub(crate) _held: host_services::RevisionPreview,
}

pub type HeadRead = Result<Option<StoredHead>, Failure>;

/// A block a paste of `be3/blocks` placed (`Editor::paste_blocks`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pasted {
    pub block: Uuid,
    pub block_type: Uuid,
    /// The block itself was cut, from its parent, and moves here: the host moved it, unless the
    /// editor said it `moves` it.
    pub moved: bool,
    /// What it was cut from: the parent it moves from, or a block still holding the reference,
    /// which the editor moves out of there rather than adding another.
    pub cut_from: Option<Uuid>,
}

/// A file dropped on the editor from outside its host's window or picked for it
/// (`Editor::pick_file`), which the host stored, `size` bytes, as a part of the block the editor
/// edits: the editor makes a block of it by that part (`Blob::stored`), which leaves its bytes
/// where they are, resealed for the new block as it is written. The part stays held while the
/// editor's block is open. `picture` is how many pixels wide and high it is, for a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredFile {
    pub name: String,
    pub size: u64,
    pub picture: Option<(u32, u32)>,
    pub stored: be_lib_parts::PartRef,
}

impl StoredFile {
    /// The file the host stored as the app protocol carries it, or none for one whose part does
    /// not decode, which is no file the host stored.
    pub fn of(file: be_sdk_api::StoredFile) -> Option<Self> {
        Some(Self {
            stored: be_sdk_api::ops::decode(&file.stored)?,
            name: file.name,
            size: file.size,
            picture: file.picture,
        })
    }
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

    /// This waker, noting in `woken` that it woke.
    pub(crate) fn noting(&self, woken: Arc<std::sync::atomic::AtomicBool>) -> Self {
        let inner = self.clone();
        let waker = Self::default();
        waker.install(move || {
            woken.store(true, std::sync::atomic::Ordering::Release);
            inner.wake();
        });
        waker
    }
}

pub(crate) struct PerformanceRecord {
    group: Arc<str>,
    measurement: PerformanceMeasurement,
}

#[derive(Clone)]
pub struct PerformanceReporter {
    pub(crate) group: Arc<str>,
    pub(crate) records: Arc<Mutex<Vec<PerformanceRecord>>>,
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
pub(crate) enum Identity {
    /// A block and the editor and view it is shown in: in another of either it is another child, of
    /// whose dock its placer has heard nothing.
    Block {
        block: Uuid,
        editor: Option<Uuid>,
        view: Option<Uuid>,
    },
    Host(HostPanel),
    Window(HostWindowId),
    Creation(Uuid, String),
    ArtifactSettings(Uuid),
    DockTab(be_sdk_api::DockTabPath),
    Picker(BlockFilter),
    Rename(Uuid),
    Export(Uuid, String),
}

impl Identity {
    pub(crate) fn of(content: &ChildContent) -> Self {
        match content {
            ChildContent::Block {
                block_id,
                block_type: _,
                view_block,
                editor,
            } => Self::Block {
                block: *block_id,
                editor: *editor,
                view: *view_block,
            },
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
pub(crate) struct Children {
    placing: HashMap<ViewId, Placing>,
    identities: HashMap<ChildKey, ChildId>,
    tab_views: HashMap<u64, ViewId>,
    next: u64,
}

impl Children {
    pub(crate) fn identify(
        &mut self,
        view: ViewId,
        dock_tab: Option<u64>,
        identity: Identity,
    ) -> ChildId {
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

    pub(crate) fn place(&mut self, view: ViewId, placed: ChildPlacement) {
        self.placing
            .entry(view)
            .or_default()
            .placements
            .push(placed);
    }

    /// The child whose dock the tab is in that `child` shows the body of, or `child` itself: what
    /// a child of a joined dock shows is placed there.
    fn holder(&self, child: ChildId) -> ChildId {
        let mut placed = self.identities.iter();
        let shown = placed.find(|(_, placed)| **placed == child);
        match shown {
            Some(((_, Identity::DockTab(path), _), _)) => path.via.first().copied(),
            _ => None,
        }
        .unwrap_or(child)
    }

    fn placed_in(&self, scope: ChildScope, view: ViewId) -> bool {
        match scope {
            ChildScope::View(held) => held == view,
            ChildScope::DockTab(tab) => self.tab_views.get(&tab) == Some(&view),
        }
    }
}

pub(crate) type Opening = Box<dyn FnOnce(&Host, EditorInstanceId)>;

#[derive(Default)]
pub(crate) struct Watches {
    pub(crate) values: HashMap<TypeId, Rc<dyn Any>>,
    watched: HashSet<TypeId>,
    opening: Vec<Opening>,
}

/// How long none is written before the view state held is sent.
const STILL: Duration = Duration::from_secs(1);

/// The longest any is held, the most that is lost should the app be killed.
pub(crate) const LONGEST: Duration = Duration::from_secs(5);

pub(crate) struct HeldViewState {
    /// When the first of it was written, on the frame clock, as `due` is.
    since: Duration,
    due: Duration,
    release: Rc<dyn Fn()>,
}

/// How the content of an instance's own block stands with it.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum OwnContent {
    /// It never asked for it, so it has not joined the replica.
    #[default]
    Unasked,
    /// It asked, and no answer came since.
    Coming,
    /// An answer came, or may be dropped as it comes.
    Came,
}

/// What an editor's host said to it, and what the editor has yet to tell the host: what the
/// `Editor`s of one instance share. A test sets here what its host would say.
#[derive(Clone, Default)]
pub struct Host(Rc<Fields>);

impl std::ops::Deref for Host {
    type Target = Fields;

    fn deref(&self) -> &Fields {
        &self.0
    }
}

#[derive(Default)]
pub struct Fields {
    pub(crate) waker: Waker,
    /// What this editor tells the shell, in the order it made it (`shell-message`); the frame
    /// sends them in one `tell`.
    pub(crate) told: RefCell<Vec<ShellMessage>>,
    /// What its notices offer to do, by what they say, numbered by where they are here: one that
    /// says the same takes the place of the one before.
    pub(crate) offers: RefCell<Vec<(String, Rc<dyn Fn()>)>>,
    /// The number of the copy it started last.
    pub(crate) copies: Cell<u64>,
    pub(crate) watches: RefCell<Watches>,
    pub(crate) picked: Cell<bool>,
    /// What the editor says of itself to its host and to what placed it, which its session
    /// sends as it changes.
    pub(crate) said: Rc<RefCell<EditorState>>,
    /// Whether it is a picker showing a card (`view-size.card`).
    pub(crate) card: Cell<bool>,
    /// Another app asked something of it, or has another menu for it to show, since
    /// `take_asked_by_another_app`.
    pub(crate) asked_by_another_app: Cell<bool>,
    /// The last id given a gesture of this editor's (`LiveContent::begin_gesture`), unique
    /// across the blocks it edits.
    pub(crate) gestures: Cell<u64>,
    pub(crate) opens: RefCell<Vec<OpenRequest>>,
    /// What the app's manifest says this editor can do (`editors.<name>.capabilities`).
    pub(crate) capabilities: RefCell<crate::EditorCapabilities>,
    pub(crate) drags_heard: RefCell<Vec<DragHeard>>,
    /// It heard a drop it has yet to answer.
    pub(crate) drop_owed: Cell<bool>,
    pub(crate) hosting: Cell<Option<HostingHere>>,
    pub(crate) happened: Happened,
    pub(crate) focused: RefCell<Focus>,
    /// What the host answered of each subject watched, but for blocks and their sizes, which the
    /// graph has.
    pub(crate) answered: RefCell<HashMap<BlockSubject, BlockValue>>,
    pub(crate) searches: RefCell<HashMap<crate::Search, crate::SearchResults>>,
    pub(crate) watched_searches: Counted<crate::Search>,
    pub(crate) shows_watched: Cell<bool>,
    pub(crate) block_types: RefCell<Rc<BlockCatalog>>,
    pub(crate) instance: Cell<Option<EditorInstanceId>>,
    pub(crate) tasks: RefCell<Vec<Task>>,
    pub(crate) editable: Cell<bool>,
    pub(crate) block_type: Cell<Option<Uuid>>,
    pub(crate) client_id: Cell<Uuid>,
    /// Whether the instance's own content was heard of: it arrived, or why it does not.
    pub(crate) heard_content: Cell<bool>,
    /// What the account's settings on this device are read from (`opening.settings`).
    pub(crate) settings_blocks: RefCell<Rc<[(Uuid, Uuid)]>>,
    pub(crate) view_block: Cell<Option<Uuid>>,
    pub(crate) view: Cell<Option<ViewFrame>>,
    pub(crate) host_palette: Cell<bool>,
    pub(crate) performance: Arc<Mutex<Vec<PerformanceRecord>>>,
    pub(crate) showing: Cell<Option<be_sdk_api::View>>,
    /// The rect of its content in each view, as it last said.
    pub(crate) contents: RefCell<HashMap<ViewId, Rect>>,
    pub(crate) children: RefCell<Children>,
    pub(crate) child_statuses: RefCell<HashMap<ChildId, ChildStatus>>,
    pub(crate) presenting: Cell<bool>,
    pub(crate) on_canvas: Cell<bool>,
    pub(crate) on_phone: Cell<bool>,
    pub(crate) visible: Cell<bool>,
    pub(crate) child_details: RefCell<HashSet<ChildId>>,
    pub(crate) child_focuses: RefCell<HashSet<ChildId>>,
    /// Each view's menu, with the actions it names.
    pub(crate) menus: RefCell<std::collections::BTreeMap<ViewId, ViewState>>,
    /// A menu changed since `take_menus_changed`.
    pub(crate) menus_changed: Cell<bool>,
    pub(crate) chrome: Cell<Option<FrameChrome>>,
    pub(crate) placed_content: Cell<Option<Rect>>,
    pub(crate) frame_anchor: Cell<Option<Rect>>,
    pub(crate) content_updates: RefCell<HashMap<Option<Uuid>, Vec<ToEditor>>>,
    /// The projection of each block other than the instance's own, while one is held: every
    /// editor of the instance shares it, since all take the block's one queue of updates.
    pub(crate) projections: RefCell<HashMap<Uuid, std::rc::Weak<dyn std::any::Any>>>,
    pub(crate) followed: RefCell<HashMap<Option<Uuid>, usize>>,
    /// How the content of its own block stands, which it asks for before anybody follows it.
    pub(crate) own_content: Cell<OwnContent>,
    pub(crate) content_operations: RefCell<Vec<ContentOperation>>,
    /// Has the projection of each block followed take in the answers to its own edits, and say
    /// whether they are for a frame to tell of (`receive_from_replica`).
    pub(crate) answers: RefCell<HashMap<Option<Uuid>, Rc<dyn Fn() -> bool>>>,
    /// The view state written and not sent yet (`Editor::set_view_state`).
    pub(crate) held_view_state: RefCell<Option<HeldViewState>>,
    pub(crate) resend_requests: RefCell<Vec<Option<Uuid>>>,
    pub(crate) watched_content: RefCell<std::collections::BTreeMap<Uuid, Uuid>>,
    pub(crate) replaced: RefCell<Vec<ReplacedContent>>,
    pub(crate) shown: RefCell<Vec<ShownPresence>>,
    pub(crate) peers: RefCell<HashMap<Option<Uuid>, Vec<PeerPresence>>>,
    pub(crate) sent_to_peers: RefCell<Vec<SentToPeers>>,
    pub(crate) reported_content: RefCell<Option<std::collections::BTreeMap<Uuid, Uuid>>>,
    pub(crate) graph: Rc<crate::graph::GraphState>,
    pub(crate) account: Cell<Uuid>,
    pub(crate) organization: Cell<Uuid>,
    /// Whether it offers sharing (`opening.offers-share`).
    pub(crate) offers_share: Cell<bool>,
    pub(crate) page_origin: RefCell<String>,
    pub(crate) module: RefCell<std::rc::Weak<crate::module::ModuleState>>,
    pub(crate) docks: RefCell<crate::docks::Docks>,
    /// The docks of the children it placed.
    pub(crate) child_docks: Rc<RefCell<be_sdk_api::ChildDocks>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplacedContent {
    pub block: Uuid,
    pub content_type: Uuid,
    pub content: be_lib_parts::WrittenContent,
}

impl Host {
    pub(crate) fn new(waker: Waker) -> Self {
        Self(Rc::new(Fields {
            waker,
            ..Fields::default()
        }))
    }

    /// What the app's manifest says this editor can do (`editors.<name>.capabilities`), such as
    /// whether the host gives it a camera (`pan_and_zoom`).
    pub(crate) fn capabilities(&self) -> crate::EditorCapabilities {
        *self.capabilities.borrow()
    }

    /// As the manifest says; a test harness sets it for the editor it runs.
    pub fn set_capabilities(&self, capabilities: crate::EditorCapabilities) {
        *self.capabilities.borrow_mut() = capabilities;
    }

    pub(crate) fn told(&self) -> &Rc<Told> {
        &self.graph.told
    }

    /// Whether another app asked something of this editor since last asked.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn take_asked_by_another_app(&self) -> bool {
        self.asked_by_another_app.take()
    }

    pub(crate) fn asked_by_another_app(&self) {
        self.asked_by_another_app.set(true);
        self.changed();
    }

    pub(crate) fn changed(&self) {
        self.told().raise();
    }

    /// An id for a new gesture of this editor's.
    pub(crate) fn next_gesture(&self) -> u64 {
        self.gestures.set(self.gestures.get() + 1);
        self.gestures.get()
    }

    pub(crate) fn reveal(&self, at: be_sdk_api::SearchLocation) {
        self.happened.reveals.came_last(at);
        self.changed();
    }

    pub(crate) fn resized(&self, size: Vec2) {
        self.happened.resizes.came_last(size);
        self.changed();
    }

    pub(crate) fn member(&self, event: be_sdk_api::blocks::MemberEvent) {
        self.happened.members.came(event);
        self.changed();
    }

    pub(crate) fn channel(&self, event: be_sdk_api::blocks::ChannelEvent) {
        self.happened.channel.came(event);
        self.changed();
    }

    pub(crate) fn set_hosting(&self, hosting: HostingHere) {
        if self.hosting.replace(Some(hosting)) != Some(hosting) {
            self.told().changed(Subject::Hosting);
        }
    }

    pub fn request(&self, mut request: ShellRequest) {
        if let ShellRequest::Show(
            ShowRequest::Block(OpenRequest {
                from: Some(from), ..
            })
            | ShowRequest::History(HistoryRequest {
                from: Some(from), ..
            }),
        ) = &mut request
        {
            *from = self.children.borrow().holder(*from);
        }
        self.happened.requests.came(request);
        self.asked_by_another_app();
    }

    pub(crate) fn wants_shows(&self) -> bool {
        self.shows_watched.get()
    }

    pub(crate) fn card(&self) -> bool {
        self.card.get()
    }

    /// Has the editor say of itself what `change` makes of what it says.
    pub(crate) fn say(&self, change: impl FnOnce(&mut EditorState)) {
        change(&mut self.said.borrow_mut());
    }

    /// What the editor says of itself.
    pub(crate) fn said(&self) -> std::cell::Ref<'_, EditorState> {
        self.said.borrow_mut().handles_dismiss = self.happened.dismissals.has_listener();
        self.said.borrow()
    }

    /// Has the host say `W` for the editor's life, unless it does.
    pub(crate) fn watch<W: Watched>(&self) {
        let mut watches = self.watches.borrow_mut();
        if !watches.watched.insert(TypeId::of::<W>()) {
            return;
        }
        watches.opening.push(Box::new(|host: &Host, instance| {
            let host = host.clone();
            crate::asked::follow(asking(Some(instance), W::open), move |value| {
                host.set_watched::<W>(&value);
            });
        }));
    }

    /// Opens a watch of `W` of its own and calls `each` with every value the host gives it,
    /// until the subscription is dropped or the editor closes, which closes the watch. Unlike
    /// `watch`, whose one watch stays open for the editor's life, each call opens a new
    /// watch: for a watch whose opening starts something on the host, as an input capture's
    /// does.
    pub(crate) fn follow_watch<W: Watched>(
        &self,
        each: impl Fn(W::Value) + 'static,
    ) -> Subscription {
        let task = Task::default();
        let started = task.clone();
        self.watches
            .borrow_mut()
            .opening
            .push(Box::new(move |host: &Host, instance| {
                let host = host.clone();
                crate::asked::run(&started, async move {
                    let mut watch = asking(Some(instance), W::open);
                    while let Some(value) = watch.recv().await {
                        each(value);
                        host.changed();
                        host.waker.wake();
                    }
                });
            }));
        self.keep_task(&task);
        self.changed();
        Subscription::new(move || task.cancel())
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
        watches.values.insert(key, Rc::new(value.clone()));
        drop(watches);
        self.told().changed(Subject::Watch(key));
        // A value comes from a task, not from a call the host made to the editor, so nothing
        // else tells the runtime this editor has a frame to draw: without it the page keeps
        // what it showed until something else wakes the editor.
        self.waker.wake();
    }

    pub(crate) fn take_watch_openings(&self) -> Vec<Opening> {
        std::mem::take(&mut self.watches.borrow_mut().opening)
    }

    /// Keeps what the host answered of `subject`, one of those `answered` has.
    pub(crate) fn answer(&self, subject: BlockSubject, value: BlockValue) {
        self.graph.watches.heard(&subject);
        let before = self.answered.borrow_mut().insert(subject, value);
        if before.as_ref() != self.answered.borrow().get(&subject) {
            self.told().changed(Subject::Block(subject));
        }
    }

    pub(crate) fn take_search_watch(&self) -> Option<Vec<crate::Search>> {
        if !self.watched_searches.take_changed() {
            return None;
        }
        let watched = |search: &crate::Search| self.watched_searches.holds(search);
        self.searches
            .borrow_mut()
            .retain(|search, _| watched(search));
        Some(self.watched_searches.keys())
    }

    pub fn set_search(&self, search: crate::Search, results: crate::SearchResults) {
        self.watched_searches.heard(&search);
        let mut searches = self.searches.borrow_mut();
        let before = searches.insert(search.clone(), results);
        let differs = before.as_ref() != searches.get(&search);
        drop(searches);
        if differs {
            self.told().changed(Subject::Search(search));
        }
    }

    /// Asks the host to act on a block (`blocks.act`), after everything the editor asked of
    /// the graph before, which goes in the same queue.
    pub(crate) fn command(&self, block_id: Uuid, command: BlockCommand) {
        self.graph.push(crate::graph::GraphCommand::Act {
            id: block_id,
            command,
        });
    }

    /// Keeps `run` for a notice that says `message`: the number it is taken by (`take_offer`).
    pub(crate) fn offered(&self, message: &str, run: Rc<dyn Fn()>) -> u64 {
        let mut offers = self.offers.borrow_mut();
        let at = offers.iter().position(|(said, _)| said == message);
        let at = at.unwrap_or(offers.len());
        match offers.get_mut(at) {
            Some(offer) => offer.1 = run,
            None => offers.push((message.to_owned(), run)),
        }
        at as u64
    }

    /// The person took what the notice numbered `id` offers.
    pub(crate) fn take_offer(&self, id: u64) {
        let run = usize::try_from(id)
            .ok()
            .and_then(|id| Some(Rc::clone(&self.offers.borrow().get(id)?.1)));
        if let Some(run) = run {
            run();
        }
    }

    /// Tells the shell `message`, after what the editor told it before.
    pub(crate) fn tell(&self, message: ShellMessage) {
        self.told.borrow_mut().push(message);
    }

    /// Tells the shell `message` in place of one of its kind still waiting to be sent, where
    /// only the latest matters (a paste asked).
    pub(crate) fn tell_latest(&self, message: ShellMessage) {
        let kind = std::mem::discriminant(&message);
        let mut told = self.told.borrow_mut();
        told.retain(|waiting| std::mem::discriminant(waiting) != kind);
        told.push(message);
    }

    /// Takes what the editor told the shell, in the order it told it.
    pub fn take_told(&self) -> Vec<ShellMessage> {
        std::mem::take(&mut self.told.borrow_mut())
    }

    pub(crate) fn set_focused(&self, focused: Focus) {
        let before = self.focused.replace(focused);
        if before != *self.focused.borrow() {
            self.told().changed(Subject::Focus);
        }
    }

    /// Answers a drop the editor left unanswered this frame: it did not take it.
    pub(crate) fn refuse_owed_drop(&self) {
        if self.drop_owed.get() {
            self.answer_drop(None);
        }
    }

    pub(crate) fn answer_drop(&self, put: Option<Rect>) {
        self.drop_owed.set(false);
        self.tell(ShellMessage::Dropped(put));
    }

    pub(crate) fn drag_heard(&self, heard: DragHeard) {
        if matches!(&heard, DragHeard::Over(Some(over)) if over.dropped) {
            self.drop_owed.set(true);
        }
        self.drags_heard.borrow_mut().push(heard);
    }

    /// Everything the editor watches through `blocks.watch`, once it changed since the last
    /// call.
    pub(crate) fn take_block_subjects(&self) -> Option<std::collections::BTreeSet<BlockSubject>> {
        let watches = &self.graph.watches;
        if !watches.take_changed() {
            return None;
        }
        self.graph.let_go();
        self.answered
            .borrow_mut()
            .retain(|subject, _| watches.holds(subject));
        Some(watches.keys().into_iter().collect())
    }

    pub fn editable(&self) -> bool {
        self.editable.get()
    }

    pub fn block_type(&self) -> Option<Uuid> {
        self.block_type.get()
    }

    pub fn set_block_type(&self, block_type: Uuid) {
        self.block_type.set(Some(block_type));
    }

    pub fn set_block_content(&self, content: HostContent) {
        self.heard_content.set(true);
        self.update_content(None, ToEditor::Snapshot(content.snapshot()));
    }

    /// The same of another block that the editor reads.
    pub fn set_content_of(&self, block: Uuid, content: HostContent) {
        self.update_content(Some(block), ToEditor::Snapshot(content.snapshot()));
    }

    /// Takes what a replica sent, and says whether it is for a frame to tell of. The replica's
    /// answers to the editor's own edits are not, unless it took one otherwise than it was
    /// made: the editor shows them already.
    pub(crate) fn receive_from_replica(&self, block: Option<Uuid>, message: ToEditor) -> bool {
        if let ToEditor::Operations(operations) = &message
            && operations.iter().all(|operation| operation.mine)
            && !self.content_updates.borrow().contains_key(&block)
            && self.followed.borrow().get(&block) == Some(&1)
        {
            let adopt = self.answers.borrow().get(&block).cloned();
            if let Some(adopt) = adopt {
                self.content_updates
                    .borrow_mut()
                    .insert(block, vec![message]);
                let tells = adopt();
                if tells {
                    // Pumped as an update is, by whatever it left for a frame.
                    self.update_content(block, ToEditor::Operations(Vec::new()));
                }
                return tells;
            }
        }
        match message {
            ToEditor::Presence { peers, .. } => self.set_peers(block, peers),
            // They are for a replica outside the apps, such as a terminal's host.
            ToEditor::PeerMessages(_) => {}
            content @ (ToEditor::Snapshot(_)
            | ToEditor::GestureEnded { .. }
            | ToEditor::Operations(_)
            | ToEditor::Range { .. }
            | ToEditor::PartPut { .. }
            | ToEditor::Appended { .. }
            | ToEditor::Logged { .. }
            | ToEditor::Refused(_)
            | ToEditor::LogRead { .. }
            | ToEditor::Lacking { .. }
            | ToEditor::Failed(_)) => {
                let arrived = matches!(content, ToEditor::Snapshot(_) | ToEditor::Failed(_));
                if block.is_none() && arrived {
                    self.own_content.set(OwnContent::Came);
                    self.heard_content.set(true);
                }
                if self.followed.borrow().contains_key(&block) {
                    self.update_content(block, content);
                }
            }
        }
        true
    }

    fn update_content(&self, block: Option<Uuid>, update: ToEditor) {
        self.content_updates
            .borrow_mut()
            .entry(block)
            .or_default()
            .push(update);
        self.changed();
    }

    pub(crate) fn updated_content(&self) -> Vec<Option<Uuid>> {
        self.content_updates.borrow().keys().copied().collect()
    }

    pub(crate) fn take_content_updates(&self, block: Option<Uuid>) -> Vec<ToEditor> {
        self.content_updates
            .borrow_mut()
            .remove(&block)
            .unwrap_or_default()
    }

    pub(crate) fn follow(&self, block: Option<Uuid>) {
        let mut followed = self.followed.borrow_mut();
        let count = followed.entry(block).or_default();
        *count += 1;
        // What was asked for before anybody followed it (`hear_of`) is the first follower's
        // while it is on its way; what came by then was not kept.
        let coming = block.is_none() && self.own_content.get() == OwnContent::Coming;
        if *count > 1 || !coming {
            self.request_content_resend(block);
        }
    }

    pub(crate) fn take_answers(&self, block: Option<Uuid>, adopt: Rc<dyn Fn() -> bool>) {
        self.answers.borrow_mut().insert(block, adopt);
    }

    pub(crate) fn unfollow(&self, block: Option<Uuid>) {
        let mut followed = self.followed.borrow_mut();
        let Some(count) = followed.get_mut(&block) else {
            return;
        };
        *count -= 1;
        if *count == 0 {
            followed.remove(&block);
            self.answers.borrow_mut().remove(&block);
            self.content_updates.borrow_mut().remove(&block);
            // What is still on its way may be dropped as it comes.
            if block.is_none() {
                self.own_content.set(OwnContent::Came);
            }
        }
    }

    /// Joins its own block's replica, unless the instance has: what it hears of the peers comes
    /// from then on, and what it says of the block reaches it. The replica answers whatever joins
    /// an editor with the content, so asking for the content is always what does. Another block's
    /// is joined as it is followed.
    pub(crate) fn hear_of(&self) {
        if self.own_content.get() == OwnContent::Unasked {
            self.request_content_resend(None);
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
            | FromEditor::Break) => {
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

    /// Has `release` send the view state held once none was written for `STILL`, or some has waited
    /// for `LONGEST`.
    pub(crate) fn hold_view_state(&self, release: Rc<dyn Fn()>) {
        let now = crate::clock::frame_now();
        let since = self.held_view_state.take().map_or(now, |held| held.since);
        *self.held_view_state.borrow_mut() = Some(HeldViewState {
            since,
            due: (now + STILL).min(since + LONGEST),
            release,
        });
        // A frame says when what is held is due (`Panes::run`), so one is asked for unless this is
        // written in one.
        let framing = self.module().is_some_and(|module| module.framing());
        if self.settle_view_state().is_some() && !framing {
            self.waker.wake();
        }
    }

    pub(crate) fn holds_view_state(&self) -> bool {
        self.held_view_state.borrow().is_some()
    }

    /// Sends the view state held, if any is.
    pub(crate) fn release_view_state(&self) {
        let held = self.held_view_state.borrow_mut().take();
        if let Some(held) = held {
            (held.release)();
        }
    }

    /// Sends the view state held if it is due, or says how long it is until then.
    pub(crate) fn settle_view_state(&self) -> Option<Duration> {
        let due = self.held_view_state.borrow().as_ref()?.due;
        let left = due.saturating_sub(crate::clock::frame_now());
        if left.is_zero() {
            self.release_view_state();
            return None;
        }
        Some(left)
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

    pub(crate) fn take_outgoing(
        &self,
        mut send: impl FnMut(Option<Uuid>, FromEditor) -> Option<FromEditor>,
    ) {
        let resends = std::mem::take(&mut *self.resend_requests.borrow_mut());
        let operations = std::mem::take(&mut *self.content_operations.borrow_mut());
        let shown = std::mem::take(&mut *self.shown.borrow_mut());
        let sent = std::mem::take(&mut *self.sent_to_peers.borrow_mut());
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
            } => self.sent_to_peers.borrow_mut().push(SentToPeers {
                block,
                to,
                channel,
                payload,
            }),
            message => self.content_operations.borrow_mut().push((block, message)),
        }
    }

    pub(crate) fn request_content_resend(&self, block: Option<Uuid>) {
        if block.is_none() {
            self.own_content.set(OwnContent::Coming);
        }
        let mut requests = self.resend_requests.borrow_mut();
        if !requests.contains(&block) {
            requests.push(block);
        }
        drop(requests);
        self.waker.wake();
    }

    /// Whether an editor of the instance reads its own content, which has yet to arrive.
    pub(crate) fn awaits_content(&self) -> bool {
        !self.heard_content.get() && self.followed.borrow().contains_key(&None)
    }

    pub(crate) fn watch_content(&self, block: Uuid, content_type: Uuid) {
        self.watched_content
            .borrow_mut()
            .insert(block, content_type);
    }

    /// The projection of `block` (none for the instance's own): the one an editor of this
    /// instance holds already, or a new one. A block is projected once, as one content type,
    /// since its projection takes all of its updates: none when it is held as another (block
    /// data can name a block of another type). The
    /// instance's own block is not shared here: the editors that show it share their whole
    /// cache (`Toolkit::beside`), and one made for another block must not take it over.
    pub(crate) fn projection<C>(
        &self,
        block: Option<Uuid>,
        own: Uuid,
    ) -> Option<crate::LiveContent<C>>
    where
        C: be_block_content::LiveEdit + Clone + Default + 'static,
    {
        let Some(id) = block else {
            return Some(crate::LiveContent::new(self.clone(), None, own));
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
        let live = crate::LiveContent::new(self.clone(), block, own);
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

    /// Replaces `block`'s content with `content`, written content of `content_type`, as
    /// `replace_content` does with content it writes.
    pub(crate) fn replace_written(
        &self,
        block: Uuid,
        content_type: Uuid,
        content: be_lib_parts::WrittenContent,
    ) {
        self.replaced.borrow_mut().push(ReplacedContent {
            block,
            content_type,
            content,
        });
        self.waker.wake();
    }

    pub(crate) fn show_presence(&self, block: Option<Uuid>, kind: Uuid, value: Option<Vec<u8>>) {
        if block.is_none() {
            self.hear_of();
        }
        let mut shown = self.shown.borrow_mut();
        shown.retain(|held| held.block != block || held.kind != kind);
        shown.push(ShownPresence { block, kind, value });
        self.waker.wake();
    }

    pub fn take_shown_presence(&self) -> Vec<ShownPresence> {
        std::mem::take(&mut self.shown.borrow_mut())
    }

    pub fn set_peers(&self, block: Option<Uuid>, peers: Vec<PeerPresence>) {
        let before = self.peers.borrow_mut().insert(block, peers);
        if before.as_ref() != self.peers.borrow().get(&block) {
            self.told().changed(Subject::Peers);
        }
        self.waker.wake();
    }

    pub(crate) fn send_to_peers(
        &self,
        block: Option<Uuid>,
        to: Option<u64>,
        channel: Uuid,
        payload: Vec<u8>,
    ) {
        if block.is_none() {
            self.hear_of();
        }
        self.sent_to_peers.borrow_mut().push(SentToPeers {
            block,
            to,
            channel,
            payload,
        });
        self.waker.wake();
    }

    pub fn take_sent_to_peers(&self) -> Vec<SentToPeers> {
        std::mem::take(&mut *self.sent_to_peers.borrow_mut())
    }

    pub(crate) fn take_replaced_content(&self) -> Vec<ReplacedContent> {
        std::mem::take(&mut self.replaced.borrow_mut())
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

    pub fn set_view_block(&self, view_block: Option<Uuid>) {
        self.release_view_state();
        self.view_block.set(view_block);
    }

    pub(crate) fn view(&self) -> Option<Rect> {
        self.view_frame().map(|frame| frame.view)
    }

    pub(crate) fn view_scale(&self) -> Option<f32> {
        self.view_frame().map(|frame| frame.scale)
    }

    pub(crate) fn view_frame(&self) -> Option<ViewFrame> {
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

    pub(crate) fn shown_view(&self) -> Option<ViewId> {
        self.showing.get().map(|shown| shown.id)
    }

    /// As its session does; a test harness sets it for the views it shows.
    pub fn set_instance(&self, instance: EditorInstanceId) {
        self.instance.set(Some(instance));
    }

    pub fn instance(&self) -> Option<EditorInstanceId> {
        self.instance.get()
    }

    /// Has `task` end with the editor.
    pub(crate) fn keep_task(&self, task: &Task) {
        let mut tasks = self.tasks.borrow_mut();
        tasks.retain(|task| !task.is_finished());
        tasks.push(task.clone());
    }

    pub(crate) fn cancel_tasks(&self) {
        for task in std::mem::take(&mut *self.tasks.borrow_mut()) {
            task.cancel();
        }
    }

    pub(crate) fn ask<R>(&self, ask: impl FnOnce() -> R) -> R {
        let instance = self.instance.get();
        if instance.is_some() {
            crate::link::send_graph(instance, self);
        }
        asking(instance, ask)
    }

    pub(crate) fn chrome(&self) -> FrameChrome {
        self.chrome.get().unwrap_or(FrameChrome::Drawn)
    }

    pub(crate) fn placed_content(&self) -> Option<Rect> {
        self.placed_content.get()
    }

    pub(crate) fn set_placed_content(&self, placed: Option<Rect>) {
        if self.placed_content.replace(placed) != placed {
            self.changed();
        }
    }

    pub(crate) fn set_chrome(&self, chrome: FrameChrome) {
        if self.chrome.replace(Some(chrome)) != Some(chrome) {
            self.changed();
        }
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

    /// Asks to close the artifact's settings the editor shows, storing `settings` on the artifact.
    pub(crate) fn apply_settings(&self, settings: Vec<u8>) {
        self.tell(ShellMessage::ApplySettings(settings));
        self.changed();
    }

    pub(crate) fn menus(&self) -> Ref<'_, std::collections::BTreeMap<ViewId, ViewState>> {
        self.menus.borrow()
    }

    pub(crate) fn take_menus_changed(&self) -> bool {
        self.menus_changed.take()
    }

    pub(crate) fn frame_anchor(&self) -> Option<Rect> {
        self.frame_anchor.get()
    }

    pub(crate) fn set_frame_anchor(&self, anchor: Option<Rect>) {
        if self.frame_anchor.replace(anchor) != anchor {
            self.changed();
        }
    }

    pub(crate) fn push_menu_pick(&self, view: ViewId, id: String, anchor: Option<Rect>) {
        self.happened.menu_picks.came((view, id, anchor));
        self.changed();
    }

    pub(crate) fn presenting(&self) -> bool {
        self.presenting.get()
    }

    pub(crate) fn on_canvas(&self) -> bool {
        self.on_canvas.get()
    }

    pub(crate) fn on_phone(&self) -> bool {
        self.on_phone.get()
    }

    pub(crate) fn visible(&self) -> bool {
        self.visible.get()
    }

    pub(crate) fn occlude(&self, rect: Rect) {
        let view = self.shown_view().unwrap_or(ViewId::MAIN);
        let mut children = self.children.borrow_mut();
        let placing = children.placing.entry(view).or_default();
        let after = placing.placements.len() as u32;
        placing.occluders.push(Occluder { after, rect });
    }

    pub(crate) fn child_status(&self, child: ChildId) -> Option<ChildStatus> {
        self.child_statuses.borrow().get(&child).cloned()
    }

    pub(crate) fn request_dismiss(&self) {
        self.happened.dismissals.came(());
        self.changed();
    }

    pub fn take_opens(&self) -> Vec<OpenRequest> {
        std::mem::take(&mut self.opens.borrow_mut())
    }

    pub(crate) fn set_block_types(&self, catalog: Rc<BlockCatalog>) {
        *self.block_types.borrow_mut() = catalog;
        self.told().changed(Subject::Catalog);
    }

    pub(crate) fn set_settings_blocks(&self, blocks: Rc<[(Uuid, Uuid)]>) {
        *self.settings_blocks.borrow_mut() = blocks;
    }

    pub fn client_id(&self) -> Uuid {
        self.client_id.get()
    }

    pub fn account_id(&self) -> Uuid {
        self.account.get()
    }

    pub fn organization_id(&self) -> Uuid {
        self.organization.get()
    }

    pub fn set_client_id(&self, client_id: Uuid) {
        self.client_id.set(client_id);
    }

    pub fn set_account_id(&self, account: Uuid) {
        self.account.set(account);
    }

    pub fn set_organization_id(&self, organization: Uuid) {
        self.organization.set(organization);
    }

    pub(crate) fn set_offers_share(&self, offered: bool) {
        self.offers_share.set(offered);
    }

    pub fn set_page_origin(&self, origin: String) {
        *self.page_origin.borrow_mut() = origin;
    }

    pub(crate) fn flush_changes(&self) {
        self.told().flush();
    }

    /// Tells the callbacks of what happened (`Happened`), at the end of the editor's turn.
    pub(crate) fn tell_happened(&self) {
        self.happened.tell(crate::toolkit::hooks().settle);
        // The host dismisses a dialog that hears no dismissal itself: one it asked of a callback
        // gone by now is answered as it would have.
        if self.happened.dismissals.forget_unheard() {
            self.close_dialog(DialogAnswer::Dismissed);
        }
    }

    /// Closes the dialog the editor is, with `answer`.
    pub(crate) fn close_dialog(&self, answer: DialogAnswer) {
        self.tell(ShellMessage::CloseDialog(answer));
        self.changed();
    }

    pub fn set_blocks(&self, query: crate::BlockQuery, blocks: Vec<crate::BlockInfo>) {
        self.graph.set_result(query, blocks);
        self.waker.wake();
    }

    pub fn fail_blocks(&self, query: crate::BlockQuery, error: String) {
        self.graph.set_failure(query, error);
        self.waker.wake();
    }

    /// What `query` finds, which failed, is asked for again: it is loading until it is answered.
    pub fn await_blocks(&self, query: crate::BlockQuery) {
        self.graph.set_waiting(query);
        self.waker.wake();
    }

    pub fn set_sizes(
        &self,
        query: crate::BlockQuery,
        sizes: impl IntoIterator<Item = crate::BlockSize>,
    ) {
        self.graph.set_sizes(query, sizes.into_iter().collect());
        self.waker.wake();
    }

    /// The queries whose blocks' sizes it follows.
    pub fn watched_sizes(&self) -> Vec<crate::BlockQuery> {
        let subjects = self.graph.watches.keys().into_iter();
        let sizes = subjects.filter_map(|subject| match subject {
            BlockSubject::Sizes(query) => Some(query),
            _ => None,
        });
        sizes.collect()
    }

    pub fn watched_blocks(&self) -> Vec<crate::BlockQuery> {
        let subjects = self.graph.watches.keys().into_iter();
        let blocks = subjects.filter_map(|subject| match subject {
            BlockSubject::Blocks(query) => Some(query),
            _ => None,
        });
        blocks.collect()
    }

    pub(crate) fn definition_refused(&self, block_id: Uuid) {
        self.graph.refused(block_id);
    }

    /// Whether anything listed the block (`Editor::info`).
    pub fn knows(&self, block: Uuid) -> bool {
        self.graph.known(block).is_some()
    }

    pub fn take_graph_commands(&self) -> Vec<crate::graph::GraphCommand> {
        self.graph.take_commands()
    }

    pub fn set_editable(&self, editable: bool) {
        self.editable.set(editable);
        self.changed();
    }

    pub fn set_view(&self, frame: ViewFrame) {
        self.view.set(Some(frame));
        self.changed();
    }

    pub(crate) fn report_content(&self, rect: Rect) {
        let view = self.shown_view().unwrap_or(ViewId::MAIN);
        self.contents.borrow_mut().insert(view, rect);
    }

    pub(crate) fn take_content(&self, view: ViewId) -> Option<Rect> {
        self.contents.borrow_mut().remove(&view)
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

    pub(crate) fn set_child_statuses(&self, statuses: Vec<ChildStatus>) {
        let mut current = self.child_statuses.borrow_mut();
        let mut menus = false;
        for status in statuses {
            let held = current.get(&status.child).map(|held| &held.frame);
            menus |= *held.unwrap_or(&ViewState::default()) != status.frame;
            current.insert(status.child, status);
        }
        drop(current);
        match menus {
            // Shown where this editor puts its children's menus, in the frame that shows what the
            // child drew.
            true => self.asked_by_another_app(),
            false => self.changed(),
        }
    }

    pub(crate) fn retain_child_statuses(&self, live: &HashSet<ChildId>) {
        self.child_statuses
            .borrow_mut()
            .retain(|child, _| live.contains(child));
    }

    pub(crate) fn set_on_canvas(&self, on_canvas: bool) {
        self.on_canvas.set(on_canvas);
        self.changed();
    }

    pub(crate) fn set_on_phone(&self, on_phone: bool) {
        self.on_phone.set(on_phone);
        self.changed();
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        self.visible.set(visible);
        self.changed();
    }

    pub fn set_presenting(&self, presenting: bool) {
        self.presenting.set(presenting);
        self.changed();
    }

    pub(crate) fn take_child_details(&self, child: ChildId) -> bool {
        self.child_details.borrow_mut().remove(&child)
    }

    pub(crate) fn take_child_focus(&self, child: ChildId) -> bool {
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

    pub fn set_host_palette(&self, host_palette: bool) {
        self.host_palette.set(host_palette);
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
