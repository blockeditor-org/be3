use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api::app::{DialogRequest, EditorEvent, MenuChoice};
use be_sdk_api::{
    AnchorSpace, AnchoredPlacement, ArtifactDescription, AudioCommand, BlockPick, ChildContent,
    ChildId, ChildMode, ChildPlacement, ChildPlacements, ChildStatus, DialogStatus,
    EditorInstanceId, FrameReport, FrameSpec, MenuEntry, Occluder, OpenArtifact, OpenBlock,
    OpenCreation, OpenExport, OpenHost, OpenJoin, OpenPicker, OpenRename, Opening, OpeningKind,
    PerformanceMeasurement, ScreenId, ScreenLayout, ScreenRequest, ScreenWindow, Stopped, View,
    ViewAnchor, ViewId, ViewPlacement, ViewSize, ViewportMetrics, WebViewEvent, WebViewId,
};
use be_sdk_api::{
    DescribedAction, HostView, WindowOpen, WindowRequests,
    embed::{debug::debug::Call as DebugCall, shell::Call as ShellCall},
    ops::{OpError, Outcome},
    shell_types::{
        ChildCreation, ChildMenuChoice, ClipOffer, DragStart, MenuSet, ShellMessage, ViewEnd,
    },
};
use be_sdk_app_host::{accessibility::Graft, run::Descriptions};
use be_sdk_type_guest::editor::{FromEditor, Gesture, ToEditor};
use beui::{ImeArea, Pos2, Rect, Vec2, pos2, vec2};
use std::{collections::BTreeMap, sync::Arc};
use uuid::Uuid;

use super::{
    ChildCommit, EditorAction, EditorBlock, HostAnchored, HostChild, HostChildStatus, InstanceRole,
    MAX_LIVE_CHILDREN,
    calls::{self, AppCall, BlockIds, EditorAnswer, EditorCall, Outbound},
    events::InstanceEvent,
    heads::{HeadRead, Heads},
    input::{BlockDrag, DragEvent, InputForwarder, viewport_metrics},
    members::{Members, NamesRead},
    published::{Published, Watched},
    sent::Sent,
};
use be_host_base::{host, performance};

use be_host_blocks::cuts;
mod network;
mod services;

thread_local! {
    static LAYERS_OPENED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static PRESENCE_WANTED: std::cell::RefCell<be_lib_stable_hash::HashSet<EditorInstanceId>> =
        std::cell::RefCell::default();
}

pub(super) fn want_presence(instance: EditorInstanceId, visible: bool) {
    PRESENCE_WANTED.with_borrow_mut(|wanted| match visible {
        true => wanted.insert(instance),
        false => wanted.remove(&instance),
    });
}

fn presence_wanted(instance: EditorInstanceId) -> bool {
    PRESENCE_WANTED.with_borrow(|wanted| wanted.contains(&instance))
}

/// How many of the app's layout commits a frame menu pick lets it open the host's palette
/// for: the pick runs in the app's next frame, which asks in that frame's answers.
const MENU_PICK_COMMITS: u32 = 2;

/// Counts every instance that came or went, in any app: what be-host looks at to know the
/// blocks editors show may have changed (`roles_revision`).
static ROLES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many instances ever came or went.
pub fn roles_revision() -> u64 {
    ROLES.load(std::sync::atomic::Ordering::Acquire)
}

thread_local! {
    /// The blocks this device hosts, and whether it keeps hosting each (`set_hosting`): the
    /// host's, not an app's, so it outlives an app that restarts on purpose, and its editors
    /// hear it again once reopened.
    static HOSTING: std::cell::RefCell<HashMap<Uuid, be_sdk_api::blocks::HostingHere>> =
        std::cell::RefCell::new(HashMap::default());
}

/// Says this device hosts `block` (guides/blocks/hosted.md, "Hosting"), keeps hosting it, or no
/// longer hosts it (`HostingHere::No`): its editors hear it as `editor-event.hosting`.
pub fn set_hosting(block: Uuid, hosting: be_sdk_api::blocks::HostingHere) {
    HOSTING.with(|held| match hosting {
        be_sdk_api::blocks::HostingHere::No => held.borrow_mut().remove(&block),
        hosting => held.borrow_mut().insert(block, hosting),
    });
}

fn hosting_of(block: Uuid) -> be_sdk_api::blocks::HostingHere {
    HOSTING.with(|held| {
        held.borrow()
            .get(&block)
            .copied()
            .unwrap_or(be_sdk_api::blocks::HostingHere::No)
    })
}

#[derive(Default)]
pub(super) struct Instances {
    entries: HashMap<EditorInstanceId, Instance>,
    focus: Focus,
    connection: Option<Connection>,
    next_screen: u64,
    announced: HashSet<ScreenId>,
    block_types: Option<Arc<crate::AppCatalog>>,
    /// The programs' editors, due to the app with its block types when they change.
    program_editors: be_host_base::program_editors::Hearing,
    /// What the host stack changed since the last screens.
    stack_changes: be_host_stack::ChangeWatch,
    mail: Mail,
    mailed: Vec<Outbound>,
    published: Published,
    /// What the serving code reaches of the rest (`ServingHost`).
    outside: Outside,
    waiting: HashMap<EditorInstanceId, Vec<Outbound>>,
    serial: u64,
    heard: beui::Heard,
    /// Whether its editors are those a root guest embeds, whose screens the root draws and asks
    /// of the app itself (`Forwarded`): each is served with no screen of the host's.
    forwarded: bool,
    /// What the host serves the app's editors of their blocks (`Serving`).
    serving: Serving,
}

/// What the host serves an app's editors of their blocks, apart from their screens, so it moves
/// to be-host-blocks (plans/host_as_platform_adapter.md, 5e1).
#[derive(Default)]
struct Serving {
    /// What it serves each instance of its blocks, with the instance's role: kept beside
    /// `Instances::entries`, an instance taken in adds its entry and one closed
    /// (`Instances::remove`) removes it.
    blocks: HashMap<EditorInstanceId, InstanceBlocks>,
    /// The mail the serving code hears (`ServingMail`).
    mail: ServingMail,
    network: Vec<String>,
    /// Whether the app's manifest sets `block_agents`.
    block_agents: bool,
    /// Whether the app's manifest sets `sharing`.
    sharing: bool,
    app_id: String,
    services: services::Services,
    fetches: network::Fetches,
    epoch: u64,
    owners: HashMap<be_sdk_api::ops::OpId, EditorInstanceId>,
    early_shows: HashMap<EditorInstanceId, Vec<be_sdk_api::blocks::ShowRequest>>,
    accepted: Vec<be_sdk_api::ops::OpId>,
    relaying: HashSet<EditorInstanceId>,
}

/// What the host serves an editor of its blocks, apart from its screens, so it moves to
/// be-host-blocks (plans/host_as_platform_adapter.md, 5e1).
struct InstanceBlocks {
    role: InstanceRole,
    /// Blocks it made in this run, the only ones an app whose manifest does not set `sharing`
    /// may open to anyone inside (`services::refuses_sharing`).
    made: HashSet<Uuid>,
    /// An editor opened as a Join member of its block (`opening-kind.join`), given no content,
    /// only the block's host channel: one whose access crosses between Join and View is closed
    /// at the app and opened again as the other kind.
    joined: bool,
    heads: Heads,
    members: Members,
    revision_previews: HashMap<be_sdk_api::ops::OpId, services::RevisionPreview>,
    content: Option<ContentLink>,
    watched: HashMap<Uuid, ContentLink>,
    shown: be_lib_stable_hash::HashSet<(Uuid, Uuid)>,
    /// Its block watches and replicas, which the library's dispatcher keeps
    /// (`be_sdk_app_host::blocks`).
    held: be_sdk_app_host::blocks::EditorBlocks,
    shows: Vec<be_sdk_api::blocks::ShowRequest>,
    /// Whether the answers to its block queries may have changed since they were offered.
    blocks_due: bool,
    /// What each search watch asks (`Subject::Search`).
    searches: std::collections::BTreeMap<be_sdk_api::ops::OpId, be_host_stack::SearchAsk>,
    /// Whether the answers to its searches may have changed since they were offered.
    searches_due: bool,
    version_sent: Option<u64>,
    stale: bool,
}

struct Mail {
    desk: host::Desk<Instances>,
    audio_changes: (host::Mailbox, host::Post<EditorInstanceId>),
}

impl Default for Mail {
    fn default() -> Self {
        let desk = host::Desk::default();
        Self {
            desk,
            audio_changes: desk.mailbox(Instances::audio_changed),
        }
    }
}

/// The mail the serving code hears: what the server and the host's services answered.
struct ServingMail {
    desk: host::Desk<Serving>,
    head_reads: (host::Mailbox, host::Post<HeadRead>),
    names_reads: (host::Mailbox, host::Post<NamesRead>),
    answers: (host::Mailbox, host::Post<services::Delivered>),
    fetched: (host::Mailbox, host::Post<network::Arrived>),
}

impl Default for ServingMail {
    fn default() -> Self {
        let desk = host::Desk::default();
        Self {
            desk,
            head_reads: desk.mailbox(Serving::head_read),
            names_reads: desk.mailbox(Serving::names_read),
            answers: desk.mailbox(Serving::service_answered),
            fetched: desk.mailbox(Serving::arrived),
        }
    }
}

/// What the serving code (`Serving`) reaches of the host that runs it, apart from the block
/// stack: what be-host-runtime keeps when the serving code moves to be-host-blocks
/// (plans/host_as_platform_adapter.md, 5e1).
trait ServingHost {
    /// The instance asked the host to open a block.
    fn open_block(
        &self,
        app_id: &str,
        instance: EditorInstanceId,
        request: be_sdk_api::blocks::OpenRequest,
    );
    /// The instance asked the host to run a command on a block.
    fn command(
        &self,
        app_id: &str,
        instance: EditorInstanceId,
        block: Uuid,
        command: be_sdk_api::BlockCommand,
    );
    /// The artifact blocks the instance watches now.
    fn artifact_watch(&self, app_id: &str, instance: EditorInstanceId, blocks: Vec<Uuid>);
    /// Asks the person to pick a file.
    fn pick_file(
        &self,
        filter: be_sdk_api::FileFilter,
        deliver: Box<dyn FnOnce(be_sdk_api::FilePick)>,
    );
    /// Whether `instance` is the shell.
    fn is_shell(&self, instance: EditorInstanceId) -> bool;
    /// The shell said whether it lays out as on a phone.
    fn set_phone_layout(&mut self, app_id: &str, instance: EditorInstanceId, on: bool);
    /// Whether `instance` closed.
    fn gone(&self, instance: EditorInstanceId) -> bool;
}

/// What `Instances` keeps that the serving code asks of it (`ServingHost`).
#[derive(Default)]
struct Outside {
    shell: Option<EditorInstanceId>,
    /// Whether the shell said it lays out as on a phone (`set-phone-layout`), as a root's host
    /// hears it of the root's shell (`Forwarded::phone_layout`).
    phone_layout: bool,
    gone: HashSet<EditorInstanceId>,
}

impl ServingHost for Outside {
    fn open_block(
        &self,
        app_id: &str,
        instance: EditorInstanceId,
        request: be_sdk_api::blocks::OpenRequest,
    ) {
        let open = OpenRequest {
            id: Uuid::from_bytes(request.block_id),
            block_type: Uuid::from_bytes(request.block_type),
            via: request.via.map(Uuid::from_bytes),
            editor: request.editor.map(Uuid::from_bytes),
            at: request.at,
        };
        super::events::emit(
            app_id,
            instance,
            InstanceEvent::Action(EditorAction::OpenBlock(open)),
        );
    }

    fn command(
        &self,
        app_id: &str,
        instance: EditorInstanceId,
        block: Uuid,
        command: be_sdk_api::BlockCommand,
    ) {
        super::events::emit(
            app_id,
            instance,
            InstanceEvent::Action(EditorAction::Command { id: block, command }),
        );
    }

    fn artifact_watch(&self, app_id: &str, instance: EditorInstanceId, blocks: Vec<Uuid>) {
        super::events::emit(app_id, instance, InstanceEvent::ArtifactWatch(blocks));
    }

    fn pick_file(
        &self,
        filter: be_sdk_api::FileFilter,
        deliver: Box<dyn FnOnce(be_sdk_api::FilePick)>,
    ) {
        host::pick_file(filter, deliver);
    }

    fn is_shell(&self, instance: EditorInstanceId) -> bool {
        self.shell == Some(instance)
    }

    fn set_phone_layout(&mut self, app_id: &str, instance: EditorInstanceId, on: bool) {
        super::runtime::ask_phone_layout(app_id, instance, on);
        self.phone_layout = on;
    }

    fn gone(&self, instance: EditorInstanceId) -> bool {
        self.gone.contains(&instance)
    }
}

impl Serving {
    fn head_read(&mut self, read: HeadRead) {
        if let Some((instance, block, commit, head)) = read.opened(self.epoch)
            && let Some(entry) = self.blocks.get_mut(&instance)
            && entry.heads.wants(block, commit)
        {
            entry.held.offer(Subject::Head(block), &head_value(head));
        }
    }

    fn names_read(&mut self, read: NamesRead) {
        if let Some((instance, named)) = read.opened(self.epoch)
            && let Some(entry) = self.blocks.get_mut(&instance)
        {
            entry.members.named(named);
            if entry.watches_members()
                && let Some(value) = entry.members.value()
            {
                entry.held.offer(Subject::Members, &value);
            }
        }
    }
}

struct Connection {
    client_id: Uuid,
}

struct Instance {
    role: InstanceRole,
    artifact: ArtifactState,
    dialog: DialogStatus,
    /// The highest `keyboard-ask` a child it placed carried that the host acted on: a commit
    /// carrying a higher one moves the keyboard to that child (`set_children`).
    keyboard_ask: u64,
    /// The child its latest ask names, until the ask is withdrawn: when the child is no longer
    /// placed, the compositor hears the ask stands no more.
    asked_child: Option<ChildId>,
    screens: HashMap<ViewId, Screen>,
    /// The statuses last reported of the children it placed in each view, for an editor a root
    /// guest embeds (`Forwarded`), which has no screen of the host's to keep them.
    forwarded_statuses: HashMap<ViewId, HashMap<ChildId, ChildStatus>>,
    anchored: Vec<AnchoredScreen>,
    opened: bool,
    deferred: Vec<Outbound>,
    reported_focus: Option<Focus>,
    reported_editable: Option<bool>,
    /// Whether this device hosts its block, as last told (`editor-event.hosting`).
    reported_hosting: Option<be_sdk_api::blocks::HostingHere>,
    /// The actions each view last described (`frame-report.actions`), kept while nothing asks
    /// the app to describe.
    actions: HashMap<ViewId, Vec<DescribedAction>>,
    /// Whether the person picked from its frame menu since it last asked for the palette.
    menu_picked: Option<u32>,
    /// The backdrop its views last reported (`FrameReport::backdrop`), which a view it has not
    /// reported yet is filled with.
    backdrop: Option<be_sdk_api::accessibility::Color>,
    drag_accepted: bool,
    intrinsic: Option<Vec2>,
    audio: Option<Box<dyn super::audio::AudioPlayer>>,
    reported_size: Option<Vec2>,
    picked: Option<BlockPick>,
    card: bool,
    view: Option<EditorView>,
    reported_view: Option<EditorView>,
    views: Sent<EditorView>,
    menus: BTreeMap<ViewId, Vec<be_sdk_api::MenuEntry>>,
    presenting: bool,
    presented: bool,
    reported_presenting: bool,
    published: Watched,
    unshown_web_views: Vec<WebViewId>,
    presence_visible: Option<bool>,
    /// Renders of copied representations asked of the instance, by request:
    /// `None` until it answers.
    renders: HashSet<u64>,
    next_render: u64,
}

impl InstanceBlocks {
    /// Whether its block's content, or a block's it watches besides its own (its view's state,
    /// where the text app keeps where it was left), is attached and has yet to reach it.
    fn awaits_content(&self) -> bool {
        let own = self
            .role
            .block()
            .zip(self.content.as_ref())
            .map(|(block, link)| (block.id, link));
        own.into_iter()
            .chain(self.watched.iter().map(|(block, link)| (*block, link)))
            .any(|(block, link)| {
                link.attached.is_some() && !link.delivered && be_host_stack::may_load(block)
            })
    }
}

struct ContentLink {
    content_type: Uuid,
    attached: Option<bool>,
    delivered: bool,
    /// How many times the content reached the editor after it lacked it: a `Resend` says it
    /// lacks it again (an app that starts, an editor out of step), until the answer is relayed.
    deliveries: u64,
    awaiting_preview: bool,
    /// Whether an earlier replica was started afresh (`BlockStore::replica_resumed`): until a
    /// snapshot reaches it, it is relayed nothing else, which the stack may have made for the
    /// replica that ended before it heard the resend.
    resuming: bool,
    /// The gestures the editor holds open in the block, undo groups and tentative ones, by id:
    /// a link that goes commits each undo group, kept as one step, and cancels each tentative
    /// one, whose held edits leave no trace.
    gestures: std::collections::BTreeMap<u64, Gesture>,
    described: Option<be_block_content::Entries>,
}

impl ContentLink {
    fn new(content_type: Uuid) -> Self {
        Self {
            content_type,
            attached: None,
            delivered: false,
            deliveries: 0,
            awaiting_preview: false,
            resuming: false,
            gestures: std::collections::BTreeMap::new(),
            described: None,
        }
    }

    fn describe(&mut self, block: Uuid) {
        if !be_host_stack::access(block).can_edit() {
            return;
        }
        let Some(derived) = be_host_stack::describe_block(block) else {
            return;
        };
        if self.described.as_ref() == Some(&derived) {
            return;
        }
        self.described = Some(derived.clone());
        be_host_stack::describe_implicitly(block, derived);
    }

    fn detach(&mut self, instance: EditorInstanceId, app: &str, block: Uuid, shown: &[Uuid]) {
        if self.attached.take().is_none() {
            return;
        }
        let mut goodbyes = Vec::new();
        // An undo group was written as it went, so it is kept as one step; a tentative
        // gesture's edits were never written, and leave no trace.
        for (id, begun) in std::mem::take(&mut self.gestures) {
            goodbyes.push(FromEditor::Gesture {
                id,
                gesture: match begun {
                    Gesture::BeginTentative => Gesture::Cancel,
                    _ => Gesture::Commit,
                },
            });
        }
        for kind in shown {
            goodbyes.push(FromEditor::ShowPresence {
                kind: *kind,
                value: None,
            });
        }
        for goodbye in goodbyes {
            be_host_stack::from_editor(
                block,
                instance.0,
                app,
                &be_sdk_type_api::encode_frame(&goodbye),
            );
        }
        be_host_stack::detach(block, instance.0);
    }
}

pub(super) type OpenRequest = crate::BlockOpen;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Focus {
    pub block: Option<(Uuid, Uuid)>,
    /// The editor the block is shown with when one was asked for by id.
    pub editor: Option<Uuid>,
    pub via: Vec<Uuid>,
}

#[derive(Clone, Copy)]
pub(super) struct Held {
    pub(super) rect: Rect,
    pub(super) drawn: (u32, u32),
}

#[derive(Clone, Copy, PartialEq)]
pub struct EditorView {
    pub rect: Rect,
    pub scale: f32,
}

#[derive(Default)]
struct ArtifactState {
    exporter: String,
    /// Why the instance could not make the artifact again, last it said.
    failure: Option<String>,
    data: Vec<u8>,
    description: Option<ArtifactDescription>,
    draft: Option<Vec<u8>>,
}

mod blocks;
use be_sdk_api::blocks::BlockValue;
use be_sdk_app_host::blocks::Subject;

impl Instance {
    fn new(role: InstanceRole) -> Self {
        ROLES.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        Self {
            role,
            artifact: ArtifactState::default(),
            dialog: DialogStatus::default(),
            keyboard_ask: 0,
            asked_child: None,
            screens: HashMap::default(),
            forwarded_statuses: HashMap::default(),
            anchored: Vec::new(),
            opened: false,
            deferred: Vec::new(),
            reported_focus: None,
            reported_editable: None,
            reported_hosting: None,
            actions: HashMap::default(),
            menu_picked: None,
            backdrop: None,
            drag_accepted: false,
            intrinsic: None,
            audio: None,
            reported_size: None,
            picked: None,
            card: false,
            view: None,
            reported_view: None,
            views: Sent::default(),
            menus: BTreeMap::new(),
            presenting: false,
            presented: false,
            reported_presenting: false,
            published: Watched::default(),
            unshown_web_views: Vec::new(),
            presence_visible: None,
            renders: HashSet::default(),
            next_render: 0,
        }
    }
}

impl InstanceBlocks {
    fn new(role: InstanceRole) -> Self {
        Self {
            role,
            made: HashSet::default(),
            joined: false,
            heads: Heads::default(),
            members: Members::default(),
            revision_previews: HashMap::default(),
            watched: HashMap::default(),
            shown: be_lib_stable_hash::HashSet::default(),
            held: be_sdk_app_host::blocks::EditorBlocks::default(),
            shows: Vec::new(),
            blocks_due: true,
            searches: std::collections::BTreeMap::new(),
            searches_due: true,
            version_sent: None,
            stale: true,
            content: match role {
                // A host component is attached to its block's replica as an editor is.
                InstanceRole::Editor(_, block) | InstanceRole::Host(_, block) => {
                    own_content_type(block).map(ContentLink::new)
                }
                InstanceRole::Creation(..)
                | InstanceRole::Artifact(..)
                | InstanceRole::Picker(..)
                | InstanceRole::Rename(..)
                | InstanceRole::Export(..) => None,
            },
        }
    }
}

/// Forgets what a run of the app had of `entry` once the app no longer has it open (it
/// restarted, or the instance was closed there to open as another kind), so it is opened
/// again and sent its content, blocks, keyboard focus and children's statuses afresh.
fn forget_opened(
    app_id: &str,
    heard: &beui::Heard,
    instance: EditorInstanceId,
    entry: &mut Instance,
    blocks: &mut InstanceBlocks,
) {
    entry.opened = false;
    for request in entry.renders.drain() {
        super::events::emit(
            app_id,
            instance,
            InstanceEvent::Rendered {
                request,
                body: None,
            },
        );
    }
    entry.deferred.clear();
    // The new run's editor counts its asks afresh, and an ask the old one made stands no more.
    entry.keyboard_ask = 0;
    entry.asked_child = None;
    super::events::emit(app_id, instance, InstanceEvent::KeyboardAsked(None));
    entry.reported_focus = None;
    entry.reported_editable = None;
    entry.reported_hosting = None;
    entry.reported_view = None;
    entry.reported_presenting = false;
    entry.published.forget_reported();
    blocks.heads = Heads::default();
    blocks.members = Members::default();
    // The old app's previews close with it: the new one numbers its ops afresh, so a
    // preview kept here could answer to an op of the new app's.
    for (_, preview) in blocks.revision_previews.drain() {
        if let Some(block) = preview.block() {
            be_host_stack::revisions::release(block);
        }
    }
    super::events::emit(app_id, instance, InstanceEvent::ArtifactWatch(Vec::new()));
    blocks.held.clear();
    blocks.shows.clear();
    entry.reported_size = None;
    blocks.blocks_due = true;
    blocks.version_sent = None;
    for link in blocks.content.iter_mut().chain(blocks.watched.values_mut()) {
        link.delivered = false;
    }
    for screen in entry.screens.values_mut() {
        screen.stopped = None;
        // The new runner hears everything afresh, its views without the keyboard: a screen
        // that had it keeps it, and hears so once it is announced again (`Instances::announce`).
        screen.input = InputForwarder::new(heard.clone(), screen.input.focused());
    }
    blocks.stale = true;
}

fn own_content_type(block: EditorBlock) -> Option<Uuid> {
    be_host_stack::provided(block.block_type).then_some(block.block_type)
}

impl InstanceBlocks {
    fn offer_blocks(&mut self, scope: Option<be_host_stack::Scope>) {
        if !std::mem::take(&mut self.blocks_due) {
            return;
        }
        let queries: Vec<_> = self
            .held
            .watching()
            .filter_map(|watched| match watched {
                Subject::Blocks(query) => Some(query),
                _ => None,
            })
            .collect();
        for query in queries {
            let graph_query = be_host_stack::app_graph::query_of(query);
            let mut answer = match be_host_stack::ready(graph_query) {
                true => Ok(be_host_stack::app_graph::answer(query)),
                false => match be_host_stack::failure(graph_query) {
                    Some(error) => Err(be_sdk_api::Failure::Failed(error)),
                    None => continue,
                },
            };
            if let Ok(blocks) = &mut answer {
                Instances::translated(scope, false, |visit| {
                    for block in blocks.iter_mut() {
                        block.visit_block_ids(visit);
                    }
                });
            }
            self.held
                .offer(Subject::Blocks(query), &BlockValue::Blocks(answer));
        }
    }

    fn offer_searches(&mut self, scope: Option<be_host_stack::Scope>) {
        if !std::mem::take(&mut self.searches_due) {
            return;
        }
        let asked: Vec<_> = self
            .searches
            .iter()
            .map(|(op, asked)| (*op, asked.clone()))
            .collect();
        for (op, asked) in asked {
            let Some(found) = be_host_stack::searched(&asked) else {
                continue;
            };
            let mut results = be_sdk_api::SearchResults {
                hits: found
                    .hits
                    .into_iter()
                    .map(|hit| be_sdk_api::SearchHit {
                        block_id: hit.block.into_bytes(),
                        key: hit.key,
                        snippet: hit.snippet,
                        matches: hit
                            .matches
                            .into_iter()
                            .map(|range| (range.start as u32, range.end as u32))
                            .collect(),
                    })
                    .collect(),
                complete: found.complete,
            };
            Instances::translated(scope, false, |visit| results.visit_block_ids(visit));
            self.held.offer_search(op, &results);
        }
    }

    fn search_asks(&self) -> Vec<be_host_stack::SearchAsk> {
        let mut asks: Vec<_> = self.searches.values().cloned().collect();
        asks.sort();
        asks.dedup();
        asks
    }

    fn wants(&self) -> Vec<be_host_stack::Query> {
        let mut wants: Vec<be_host_stack::Query> = self
            .held
            .watching()
            .filter_map(|watched| match watched {
                Subject::Blocks(query) => Some(be_host_stack::app_graph::query_of(query)),
                _ => None,
            })
            .collect();
        if let Some(block) = self.role.block() {
            wants.push(be_host_stack::Query::Parents(block.id));
        }
        wants.extend(
            self.watched
                .keys()
                .map(|block| be_host_stack::Query::Block(*block)),
        );
        wants
    }

    /// The versioned block whose status it watches, with its content type.
    fn versions_wanted(&self) -> Vec<(Uuid, Uuid)> {
        match self.role {
            InstanceRole::Editor(_, block)
                if be_host_stack::is_versioned(block.block_type)
                    && self
                        .held
                        .watching()
                        .any(|watched| watched == Subject::Version) =>
            {
                vec![(block.id, block.block_type)]
            }
            _ => Vec::new(),
        }
    }

    fn offer_version(&mut self) {
        if !self
            .held
            .watching()
            .any(|watched| watched == Subject::Version)
        {
            return;
        }
        if let InstanceRole::Editor(_, block) = self.role
            && be_host_stack::is_versioned(block.block_type)
            && let Some((revision, status)) =
                be_host_stack::version_since(block.id, self.version_sent)
        {
            self.version_sent = Some(revision);
            self.held
                .offer(Subject::Version, &BlockValue::Version(status));
        }
    }

    fn watches_members(&self) -> bool {
        self.held
            .watching()
            .any(|watched| watched == Subject::Members)
    }

    /// Asks the server to name its block's members, when it watches them and they may have
    /// changed, and offers the watch what is known, named from the contacts as they are now.
    fn offer_members(
        &mut self,
        instance: EditorInstanceId,
        epoch: u64,
        reads: &host::Post<NamesRead>,
    ) {
        if !self.watches_members() {
            return;
        }
        if let InstanceRole::Editor(_, block) = self.role {
            self.members.request(instance, epoch, block.id, reads);
        }
        if let Some(value) = self.members.value() {
            self.held.offer(Subject::Members, &value);
        }
    }

    fn link_mut(&mut self, block: Uuid) -> Option<&mut ContentLink> {
        if self.role.block().is_some_and(|own| own.id == block) {
            return self.content.as_mut();
        }
        self.watched.get_mut(&block)
    }

    fn holds(&self, block: Uuid) -> bool {
        (self.content.is_some() && self.role.block().is_some_and(|own| own.id == block))
            || self.watched.contains_key(&block)
    }

    fn shown_on(&self, block: Uuid) -> Vec<Uuid> {
        self.shown
            .iter()
            .filter(|(shown, _)| *shown == block)
            .map(|(_, kind)| *kind)
            .collect()
    }

    fn reattach(&mut self, instance: EditorInstanceId) {
        let own = self.role.block().map(|block| block.id);
        for (block, link) in self
            .content
            .iter_mut()
            .filter_map(|link| own.map(|own| (own, link)))
            .chain(self.watched.iter_mut().map(|(block, link)| (*block, link)))
        {
            let Some(attached) = link.attached else {
                continue;
            };
            let editable = be_host_stack::access(block).can_edit();
            if attached != editable {
                link.attached = Some(editable);
                be_host_stack::attach(block, link.content_type, instance.0, editable);
            }
        }
    }

    fn relay_frames(
        &mut self,
        instance: EditorInstanceId,
        send: &mut impl FnMut(be_sdk_api::ops::OpId, &Vec<u8>) -> bool,
    ) {
        let mut blocked = HashSet::default();
        let mut kept = Vec::new();
        for (block, frame) in be_host_stack::take_editor_frames(instance.0) {
            if blocked.contains(&block) {
                kept.push((block, frame));
                continue;
            }
            match self.relay_frame(block, &frame, send) {
                true => {}
                false => {
                    blocked.insert(block);
                    kept.push((block, frame));
                }
            }
        }
        be_host_stack::keep_editor_frames(instance.0, kept);
        let own = self.role.block().map(|block| block.id);
        let previews: Vec<Uuid> = self
            .content
            .iter()
            .filter_map(|link| own.map(|own| (own, link)))
            .chain(self.watched.iter().map(|(block, link)| (*block, link)))
            .filter(|(block, link)| link.awaiting_preview && !blocked.contains(block))
            .map(|(block, _)| block)
            .collect();
        for block in previews {
            let Some(frame) = be_host_stack::snapshot_frame(block) else {
                continue;
            };
            if self.relay_frame(block, &frame, send)
                && let Some(link) = self.link_mut(block)
            {
                link.awaiting_preview = false;
            }
        }
    }

    fn relay_frame(
        &mut self,
        block: Uuid,
        frame: &Vec<u8>,
        send: &mut impl FnMut(be_sdk_api::ops::OpId, &Vec<u8>) -> bool,
    ) -> bool {
        let Some(replica) = self.held.replica(block) else {
            return true;
        };
        let Some(link) = self.link_mut(block) else {
            return true;
        };
        let message = be_host_stack::unframe(frame).and_then(|bytes| ToEditor::decode(&bytes));
        let snapshot = matches!(message, Some(ToEditor::Snapshot(_)));
        if link.resuming && !snapshot {
            return true;
        }
        if !send(replica, frame) {
            return false;
        }
        // Only a snapshot gives the editor its content: operations or presence the replica sent
        // before it heard the editor ask again reach an editor that ignores them until it has it.
        // That the block will not open answers it as well: it waits for nothing more.
        let failed = matches!(message, Some(ToEditor::Failed(_)));
        if let Some(link) = self.link_mut(block) {
            if snapshot {
                link.resuming = false;
            }
            if snapshot && !link.delivered {
                link.deliveries += 1;
            }
            link.delivered |= snapshot || failed;
        }
        true
    }

    fn follows(&self, block: Uuid) -> bool {
        self.role.block().is_some_and(|own| {
            own.id == block || be_host_stack::revisions::source(own.id) == Some(block)
        }) || self.watched.contains_key(&block)
            || self
                .held
                .watching()
                .any(|watched| watched == Subject::History(block))
            || self.heads.follows(block)
    }
}

impl InstanceBlocks {
    fn offer_histories(&mut self) {
        let blocks: Vec<Uuid> = self
            .held
            .watching()
            .filter_map(|watched| match watched {
                Subject::History(block) => Some(block),
                _ => None,
            })
            .collect();
        for block in blocks {
            let history = self.history(block);
            self.held
                .offer(Subject::History(block), &BlockValue::History(history));
        }
    }

    fn name_content(&mut self) {
        if self
            .role
            .block()
            .is_some_and(|block| be_host_stack::revisions::source(block.id).is_some())
        {
            return;
        }
        if let (Some(block), Some(link)) = (self.role.block(), self.content.as_mut()) {
            link.describe(block.id);
        }
        for (block, link) in &mut self.watched {
            link.describe(*block);
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Placement {
    pub(super) rect: Rect,
    pub(super) clip: Rect,
}

pub(super) struct Described<'a> {
    pub(super) screen: ScreenId,
    pub(super) actions: &'a [DescribedAction],
    pub(super) focused: bool,
    pub(super) tree: &'a mut Graft,
}

struct Screen {
    input: InputForwarder,
    placement: Option<Placement>,
    request: ScreenRequest,
    last_seen: u64,
    mounted: u32,
    presented: Option<(Rect, Rect)>,
    holding: bool,
    used: Option<Vec2>,
    report: Option<FrameReport>,
    accessibility: Graft,
    dragging: Option<DragKind>,
    window: WindowRequests,
    stopped: Option<Stopped>,
    children: ChildTable,
    reported_statuses: HashMap<ChildId, ChildStatus>,
    revoked: HashSet<ChildId>,
    frame_revoked: HashSet<ChildId>,
    scales: Sent<f32>,
    spaces: Sent<Option<(AnchorSpace, f32)>>,
    fresh_space: Option<AnchorSpace>,
    serial: u64,
    kept: Option<ViewportMetrics>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DragKind {
    Block,
    Files,
}

impl Screen {
    fn new(request: ScreenRequest, pass: u64, heard: &beui::Heard) -> Self {
        Self {
            input: InputForwarder::new(heard.clone(), false),
            placement: None,
            request,
            last_seen: pass,
            mounted: 0,
            presented: None,
            holding: false,
            used: None,
            report: None,
            accessibility: Graft::new(beui::native::accessibility::next_document_id()),
            dragging: None,
            window: WindowRequests::default(),
            stopped: None,
            children: ChildTable::default(),
            reported_statuses: HashMap::default(),
            revoked: HashSet::default(),
            frame_revoked: HashSet::default(),
            scales: Sent::default(),
            spaces: Sent::default(),
            fresh_space: None,
            serial: 0,
            kept: None,
        }
    }

    fn shown_scale(&self, rect: Rect) -> Vec2 {
        let metrics = &self.request.metrics;
        let painted = self
            .scales
            .at(self.serial)
            .copied()
            .unwrap_or(metrics.scale_factor);
        let fitted = match self.request.fit {
            true => Vec2::splat(1.0),
            false => vec2(
                ratio(rect.width(), metrics.logical.x),
                ratio(rect.height(), metrics.logical.y),
            ),
        };
        fitted * ratio(painted, metrics.scale_factor)
    }

    fn anchor_shift(&self) -> Option<(AnchorSpace, Vec2, f32)> {
        self.request.anchor_space?;
        let now = self.fresh_space.or(self.request.anchor_space)?;
        let (laid, raster) = self
            .spaces
            .at(self.serial)
            .copied()
            .flatten()
            .unwrap_or((now, self.request.metrics.raster));
        let shift = now.to_host.origin - laid.to_host.origin;
        let scale = laid.to_host.scale.x;
        let pixels_per_point = match scale.is_finite() && scale > 0.0 {
            true => raster / scale,
            false => raster,
        };
        Some((now, shift, pixels_per_point))
    }

    fn unplace(&mut self) {
        self.placement = None;
        self.request.metrics = viewport_metrics(Vec2::ZERO, Rect::ZERO, 1.0, 1.0);
    }
}

struct AnchoredScreen {
    view: ViewId,
    root: ViewId,
    opened: u64,
    placement: AnchoredPlacement,
    surface: u32,
    screen: Screen,
}

fn host_anchored(root: &Screen, anchored: &[AnchoredScreen], region: ViewId) -> Vec<HostAnchored> {
    let (Some(_), Some((space, shift, pixels_per_point))) = (root.placement, root.anchor_shift())
    else {
        return Vec::new();
    };
    let bounds = space.bounds;
    anchored
        .iter()
        .filter(|anchored| anchored.root == region)
        .filter_map(|anchored| {
            let report = anchored.screen.report.as_ref()?;
            let placement = &anchored.placement;
            let shift = match placement.anchor {
                ViewAnchor::Edge(_) => Vec2::ZERO,
                ViewAnchor::Rect(_) => shift,
            };
            let to_host = placement.rect.min.to_vec2() + shift;
            let within = |rects: &[Rect]| -> Vec<Rect> {
                rects
                    .iter()
                    .map(|rect| rect.translate(to_host).intersect(bounds))
                    .filter(|rect| rect.is_positive())
                    .collect()
            };
            Some(HostAnchored {
                id: anchored.view,
                parent: (placement.parent != region).then_some(placement.parent),
                opened: anchored.opened,
                screen: anchored.screen.request.screen,
                rect: placement.rect.translate(shift),
                bounds,
                painted: within(&report.painted),
                floating: within(&report.floating),
                scrims: report
                    .scrims
                    .iter()
                    .filter_map(|scrim| {
                        let rect = scrim.rect.translate(to_host).intersect(bounds);
                        rect.is_positive().then(|| beui::layer::Scrim {
                            rect,
                            color: crate::runtime::reported_color(&scrim.color),
                            radius: scrim.radius,
                        })
                    })
                    .collect(),
                surface: anchored.surface,
                pixels_per_point,
                dismiss_on_outside_press: placement.dismiss_on_outside_press,
                trigger: placement.trigger.map(|rect| rect.translate(shift)),
                keyboard: placement.keyboard,
                blocks_owner: placement.blocks_owner,
                edge: matches!(placement.anchor, ViewAnchor::Edge(_)),
            })
        })
        .collect()
}

#[derive(Default, PartialEq)]
struct ChildTable {
    children: Vec<ChildPlacement>,
    occluders: Vec<Occluder>,
}

struct Hole {
    rect: Rect,
    occluders: Vec<Rect>,
}

#[derive(Default)]
pub(super) struct Holes {
    holes: Vec<Hole>,
}

impl Holes {
    pub(super) fn parts(&self) -> Vec<(Rect, Vec<Rect>)> {
        self.holes
            .iter()
            .map(|hole| (hole.rect, hole.occluders.clone()))
            .collect()
    }
}

pub(super) struct NextScreens {
    pub(super) opened: Vec<Outbound>,
    pub(super) screens: Vec<ScreenRequest>,
}

impl Drop for Instances {
    /// Answers the renders still asked of instances that go with their app, and says they
    /// closed.
    fn drop(&mut self) {
        if !self.entries.is_empty() {
            ROLES.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        }
        for (instance, entry) in &mut self.entries {
            for request in entry.renders.drain() {
                super::events::emit(
                    &self.serving.app_id,
                    *instance,
                    InstanceEvent::Rendered {
                        request,
                        body: None,
                    },
                );
            }
            super::events::emit(&self.serving.app_id, *instance, InstanceEvent::Closed);
        }
    }
}

impl Instances {
    /// Each instance with its role.
    pub(crate) fn roles(&self) -> impl Iterator<Item = (EditorInstanceId, InstanceRole)> + '_ {
        self.entries
            .iter()
            .map(|(instance, entry)| (*instance, entry.role))
    }

    pub(super) fn translate(&self, message: &mut impl BlockIds, inward: bool) {
        let mut carries = false;
        message.visit_block_ids(&mut |_, _, _| carries = true);
        if !carries {
            return;
        }
        let mut scopes: HashMap<EditorInstanceId, Option<be_host_stack::Scope>> =
            HashMap::default();
        message.visit_block_ids(&mut |instance, _, _| {
            scopes.entry(instance).or_insert_with(|| {
                let block = self.entries.get(&instance)?.role.block()?.id;
                let source = be_host_stack::revisions::source(block).unwrap_or(block);
                be_host_stack::with_graph(|graph| graph.scope_of(source)).flatten()
            });
        });
        be_host_stack::with_graph(|graph| {
            message.visit_block_ids(&mut |instance, role, id| {
                let scope = scopes.get(&instance).copied().flatten();
                let Some(scope) = scope else {
                    return;
                };
                let block = Uuid::from_bytes(*id);
                let translated = match inward {
                    true => graph.to_real(scope, block, role),
                    false => graph.to_local(scope, block),
                };
                *id = translated.into_bytes();
            });
        });
    }

    pub(super) fn hold_unreported(&mut self, messages: Vec<Outbound>) -> Vec<Outbound> {
        let mut passed = Vec::with_capacity(messages.len());
        for message in messages {
            match message.instance() {
                Some(instance) if !message.closes() && !self.entries.contains_key(&instance) => {
                    if !self.outside.gone.contains(&instance) {
                        self.waiting.entry(instance).or_default().push(message);
                    }
                }
                _ => passed.push(message),
            }
        }
        passed
    }

    pub(super) fn take_reported(&mut self) -> Vec<Outbound> {
        if self.waiting.is_empty() {
            return Vec::new();
        }
        let reported: Vec<EditorInstanceId> = self
            .waiting
            .keys()
            .copied()
            .filter(|instance| self.entries.contains_key(instance))
            .collect();
        reported
            .into_iter()
            .flat_map(|instance| self.waiting.remove(&instance).unwrap_or_default())
            .collect()
    }

    pub(super) fn gate(&mut self, messages: Vec<Outbound>) -> Vec<Outbound> {
        let mut allowed = Vec::with_capacity(messages.len());
        for message in messages {
            if let Some(instance) = message.instance() {
                match self.entries.get_mut(&instance) {
                    Some(entry) if entry.opened => allowed.push(message),
                    Some(entry) => entry.deferred.push(message),
                    None if message.closes() => allowed.push(message),
                    None => {}
                }
                continue;
            }
            // Input for a screen the app has not been told of yet is dropped, as for an app that
            // is not running: where the keyboard is reaches the screen once it is announced.
            match &message {
                Outbound::App(AppCall::Input(batch))
                    if !self.announced.contains(&batch.screen)
                        && !self.is_anchored_screen(batch.screen) =>
                {
                    // The replay that made the batch counted its modifiers as heard, and the
                    // app heard none of them: the next input that gets through sends them.
                    self.heard.forget();
                }
                _ => allowed.push(message),
            }
        }
        allowed
    }

    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Closes every instance as `remove` closes one, for an app that goes with its instances
    /// open (a `Forwarded` the root lets go of): they let go of what they held of the stack, so
    /// no replica keeps an editor that is gone and no block stays open or wanted for it. Dropping
    /// them could not: a drop at the thread's end reaches the stack's thread locals as they go.
    pub(super) fn close_all(&mut self) {
        let instances: Vec<EditorInstanceId> = self.entries.keys().copied().collect();
        for instance in instances {
            self.remove(instance);
        }
    }

    pub(super) fn remove(&mut self, instance: EditorInstanceId) -> bool {
        self.withdraw_all(instance);
        self.waiting.remove(&instance);
        self.outside.gone.insert(instance);
        self.serving.early_shows.remove(&instance);
        let blocks = self.serving.blocks.remove(&instance);
        let Some(entry) = self.entries.remove(&instance) else {
            return false;
        };
        let Some(mut blocks) = blocks else {
            return false;
        };
        ROLES.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        self.serving.owners.retain(|_, owner| *owner != instance);
        be_host_stack::want(be_host_stack::Owner::Editor(instance.0), Vec::new());
        be_host_stack::want_searches(be_host_stack::Owner::Editor(instance.0), Vec::new());
        be_host_stack::want_versions(be_host_stack::Owner::Editor(instance.0), Vec::new());
        be_host_stack::want_channel(be_host_stack::Owner::Editor(instance.0), None);
        let mut entry = entry;
        for request in entry.renders.drain() {
            super::events::emit(
                &self.serving.app_id,
                instance,
                InstanceEvent::Rendered {
                    request,
                    body: None,
                },
            );
        }
        super::events::emit(&self.serving.app_id, instance, InstanceEvent::Closed);
        let shown: Vec<(Uuid, Uuid)> = blocks.shown.iter().copied().collect();
        let shown_on = |block: Uuid| -> Vec<Uuid> {
            shown
                .iter()
                .filter(|(on, _)| *on == block)
                .map(|(_, kind)| *kind)
                .collect()
        };
        if let Some(block) = blocks.role.block()
            && let Some(link) = blocks.content.as_mut()
        {
            link.detach(
                instance,
                &self.serving.app_id,
                block.id,
                &shown_on(block.id),
            );
        }
        for (block, link) in &mut blocks.watched {
            link.detach(instance, &self.serving.app_id, *block, &shown_on(*block));
        }
        for preview in blocks.revision_previews.values() {
            if let Some(block) = preview.block() {
                be_host_stack::revisions::release(block);
            }
        }
        entry.opened
    }

    /// Whether the instance `instance` opened in its app.
    pub(super) fn is_open(&self, instance: EditorInstanceId) -> bool {
        self.entries
            .get(&instance)
            .is_some_and(|entry| entry.opened)
    }

    fn editable(&self, block: Uuid) -> bool {
        be_host_stack::access(block).can_edit()
    }

    fn replica_frame(&mut self, instance: EditorInstanceId, block: Uuid, frame: Vec<u8>) -> bool {
        let editable = self.editable(block);
        let viewable = be_host_stack::may_load(block);
        let Some(entry) = self.serving.blocks.get_mut(&instance) else {
            return false;
        };
        let message = be_host_stack::unframe(&frame).and_then(|bytes| FromEditor::decode(&bytes));
        if let Some(FromEditor::ShowPresence { kind, value }) = &message {
            match value.is_some() {
                true => entry.shown.insert((block, *kind)),
                false => entry.shown.remove(&(block, *kind)),
            };
        }
        let Some(link) = entry.link_mut(block) else {
            return false;
        };
        match &message {
            Some(FromEditor::Gesture {
                id,
                gesture: begun @ (Gesture::Begin | Gesture::BeginTentative),
            }) => {
                link.gestures.insert(*id, *begun);
            }
            Some(FromEditor::Gesture {
                id,
                gesture: Gesture::Commit | Gesture::Cancel,
            }) => {
                link.gestures.remove(id);
            }
            _ => {}
        }
        let resend = matches!(message, Some(FromEditor::Resend));
        if resend {
            link.delivered = false;
        }
        if let Some(source) = be_host_stack::revisions::source(block) {
            be_host_stack::revisions::load(block, source, link.content_type);
            if resend {
                link.awaiting_preview = true;
            }
            return resend;
        }
        if !viewable {
            return false;
        }
        let attaching = link.attached.is_none();
        if link.attached != Some(editable) {
            link.attached = Some(editable);
            be_host_stack::attach(block, link.content_type, instance.0, editable);
        }
        if resend && be_host_stack::snapshot_frame(block).is_some() {
            link.awaiting_preview = true;
        }
        if !(resend && attaching) {
            be_host_stack::from_editor(block, instance.0, &self.serving.app_id, &frame);
        }
        true
    }

    fn can_view(&self, block: Uuid) -> bool {
        be_host_stack::access(block).can_view()
    }

    fn connect(&mut self, client_id: Uuid) {
        self.connection = Some(Connection { client_id });
    }

    /// Takes `instance` in as an editor of `role` a root guest embeds (`Forwarded`): it opens
    /// at the next pass (`next_screens`), and is served with no screen of the host's.
    pub(super) fn open_forwarded(
        &mut self,
        instance: EditorInstanceId,
        role: InstanceRole,
        client_id: Uuid,
        block_types: &Arc<crate::AppCatalog>,
    ) {
        self.forwarded = true;
        self.connect(client_id);
        if self.block_types.is_none() {
            self.block_types = Some(Arc::clone(block_types));
        }
        self.take_in(instance, role);
    }

    /// Takes `instance` in as `role`, unless it is in already: what it shows (`Instance`) and
    /// what it is served of its blocks (`InstanceBlocks`).
    fn take_in(&mut self, instance: EditorInstanceId, role: InstanceRole) -> &mut Instance {
        self.serving
            .blocks
            .entry(instance)
            .or_insert_with(|| InstanceBlocks::new(role));
        self.entries
            .entry(instance)
            .or_insert_with(|| Instance::new(role))
    }

    pub(super) fn report(
        &mut self,
        instance: EditorInstanceId,
        shown: View,
        client_id: Uuid,
        role: InstanceRole,
        block_types: &Arc<crate::AppCatalog>,
        frame: Option<FrameSpec>,
        size: Vec2,
        visible: Rect,
        scale_factor: f32,
        pass: u64,
    ) -> ScreenId {
        self.connect(client_id);
        if self.block_types.is_none() {
            self.block_types = Some(Arc::clone(block_types));
        }
        let blocks = self
            .serving
            .blocks
            .entry(instance)
            .or_insert_with(|| InstanceBlocks::new(role));
        let entry = self
            .entries
            .entry(instance)
            .or_insert_with(|| Instance::new(role));
        if let Some(shows) = self.serving.early_shows.remove(&instance) {
            for show in shows {
                be_sdk_api::blocks::ShowRequest::queue(&mut blocks.shows, show);
            }
        }
        let next_screen = &mut self.next_screen;
        let heard = &self.heard;
        let screen = entry.screens.entry(shown.id).or_insert_with(|| {
            *next_screen += 1;
            Screen::new(
                ScreenRequest {
                    screen: ScreenId(*next_screen),
                    instance,
                    view: shown.id,
                    placement: shown.placement,
                    metrics: viewport_metrics(size, visible, scale_factor, scale_factor),
                    frame,
                    windows: false,
                    host_place: None,
                    origin: None,
                    docked: false,
                    anchor_space: None,
                    fit: false,
                },
                pass,
                heard,
            )
        });
        screen.request.metrics = viewport_metrics(size, visible, scale_factor, scale_factor);
        screen.request.frame = frame;
        screen.last_seen = pass;
        screen.request.screen
    }

    pub(super) fn mount(
        &mut self,
        instance: EditorInstanceId,
        shown: View,
        client_id: Uuid,
        role: InstanceRole,
        block_types: &Arc<crate::AppCatalog>,
    ) {
        // A view mounted again keeps the frame it was last placed with until its next placing,
        // so a child taking that frame keeps it meanwhile (`framing`).
        let frame = self
            .screen_mut(instance, shown.id)
            .and_then(|screen| screen.request.frame.clone());
        self.report(
            instance,
            shown,
            client_id,
            role,
            block_types,
            frame,
            Vec2::ZERO,
            Rect::ZERO,
            1.0,
            0,
        );
        if let Some(screen) = self.screen_mut(instance, shown.id) {
            screen.mounted += 1;
        }
    }

    pub(super) fn unmount(&mut self, instance: EditorInstanceId, region: ViewId) {
        let Some(screen) = self.screen_mut(instance, region) else {
            return;
        };
        screen.mounted = screen.mounted.saturating_sub(1);
        if screen.mounted > 0 {
            return;
        }
        screen.unplace();
    }

    pub(super) fn unplace(&mut self, instance: EditorInstanceId, region: ViewId) {
        if let Some(screen) = self.screen_mut(instance, region) {
            screen.unplace();
        }
    }

    pub(super) fn awaiting_content(&self) -> bool {
        self.entries.iter().any(|(instance, entry)| {
            entry.screens.values().any(|screen| screen.mounted > 0)
                && self
                    .serving
                    .blocks
                    .get(instance)
                    .is_some_and(InstanceBlocks::awaits_content)
        })
    }

    /// Whether an editor served for a root (`Forwarded`) waits for a block's content: the root
    /// mounts its views, so it waits whether or not this side saw one mounted.
    pub(super) fn awaiting_forwarded_content(&self) -> bool {
        self.serving
            .blocks
            .values()
            .any(InstanceBlocks::awaits_content)
    }

    /// Whether a host component is open: it has no screen to mount, so it asks for no frame,
    /// but runs, and is passed each step, for as long as it is open.
    pub(super) fn has_hosts(&self) -> bool {
        self.entries
            .values()
            .any(|entry| matches!(entry.role, InstanceRole::Host(..)))
    }

    /// Whether the host asked this app for a view of any of its instances (`report`).
    pub(super) fn has_views(&self) -> bool {
        self.entries.values().any(|entry| !entry.screens.is_empty())
    }

    pub(super) fn has_mounted(&self) -> bool {
        self.entries.iter().any(|(instance, entry)| {
            entry.screens.values().any(|screen| screen.mounted > 0)
                || entry
                    .screens
                    .get(&ViewId::MAIN)
                    .is_some_and(|screen| screen.kept.is_some() && super::docks::docked(*instance))
        })
    }

    pub(super) fn on_screen(&self, instance: EditorInstanceId) -> bool {
        self.entries
            .get(&instance)
            .is_some_and(|entry| entry.screens.values().any(|screen| screen.mounted > 0))
    }

    pub(super) fn docked_children(
        &self,
    ) -> Vec<(EditorInstanceId, Vec<super::docks::DockedChild>)> {
        self.entries
            .iter()
            .map(|(instance, entry)| {
                let revision = entry
                    .role
                    .block()
                    .is_some_and(|block| be_host_stack::revisions::source(block.id).is_some());
                let children = entry
                    .screens
                    .values()
                    .filter(|screen| screen.mounted > 0 && !revision)
                    .flat_map(|screen| &screen.children.children)
                    .filter_map(|child| match (&child.content, child.docks) {
                        (ChildContent::Block { block_id, .. }, Some(tab)) => {
                            Some(super::docks::DockedChild {
                                child: child.child,
                                tab,
                                block: Uuid::from_bytes(*block_id),
                            })
                        }
                        _ => None,
                    })
                    .collect();
                (*instance, children)
            })
            .collect()
    }

    pub(super) fn place_mounted(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        frame: Option<FrameSpec>,
        size: Vec2,
        visible: Rect,
        scale_factor: f32,
        raster: f32,
        windows: bool,
        host_place: Option<String>,
        origin: Option<Pos2>,
        anchor_space: Option<AnchorSpace>,
        fit: bool,
    ) {
        let Some(screen) = self.screen_mut(instance, region) else {
            return;
        };
        screen.fresh_space = anchor_space;
        if !only_moved(screen.request.anchor_space, anchor_space) {
            screen.request.anchor_space = anchor_space;
        }
        let metrics = viewport_metrics(size, visible, scale_factor, raster);
        if region == ViewId::MAIN && metrics.pixel_width > 0 && metrics.pixel_height > 0 {
            screen.kept = Some(metrics);
        }
        if screen.request.metrics != metrics
            || screen.request.frame != frame
            || screen.request.windows != windows
            || screen.request.host_place != host_place
            || screen.request.origin != origin
            || screen.request.fit != fit
        {
            screen.request.fit = fit;
            screen.request.metrics = metrics;
            screen.request.frame = frame;
            screen.request.windows = windows;
            screen.request.host_place = host_place;
            screen.request.origin = origin;
        }
    }

    pub(super) fn refresh_anchoring_views(&mut self) -> bool {
        let hosting: Vec<(EditorInstanceId, ViewId)> = self
            .entries
            .iter()
            .flat_map(|(instance, entry)| {
                entry
                    .anchored
                    .iter()
                    .map(move |anchored| (*instance, anchored.root))
            })
            .collect();
        hosting
            .into_iter()
            .fold(false, |refreshed, (instance, region)| {
                self.refresh_anchor_space(instance, region) || refreshed
            })
    }

    pub(super) fn refresh_anchor_space(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
    ) -> bool {
        let Some(screen) = self.screen_mut(instance, region) else {
            return false;
        };
        let fresh = screen.fresh_space;
        let changed = screen.request.anchor_space != fresh;
        screen.request.anchor_space = fresh;
        changed
    }

    pub(super) fn stopped(&self, instance: EditorInstanceId, region: ViewId) -> Option<&Stopped> {
        self.entries
            .get(&instance)?
            .screens
            .get(&region)?
            .stopped
            .as_ref()
    }

    pub(super) fn placement(
        &self,
        instance: EditorInstanceId,
        region: ViewId,
    ) -> Option<Placement> {
        self.entries.get(&instance)?.screens.get(&region)?.placement
    }

    pub(super) fn view_request_of(&self, screen: ScreenId) -> Option<&ScreenRequest> {
        self.entries.values().find_map(|entry| {
            entry
                .screens
                .values()
                .map(|held| &held.request)
                .find(|request| request.screen == screen)
        })
    }

    pub(super) fn request_of(&self, screen: ScreenId) -> Option<&ScreenRequest> {
        self.entries.values().find_map(|entry| {
            entry
                .screens
                .values()
                .map(|held| &held.request)
                .chain(entry.anchored.iter().map(|held| &held.screen.request))
                .find(|request| request.screen == screen)
        })
    }

    pub(super) fn screen_id(&self, instance: EditorInstanceId, region: ViewId) -> Option<ScreenId> {
        Some(
            self.entries
                .get(&instance)?
                .screens
                .get(&region)?
                .request
                .screen,
        )
    }

    pub(super) fn back(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        gesture: beui::BackGesture,
    ) -> Vec<AppCall> {
        let announced = &self.announced;
        let Some(screen) = self
            .entries
            .get_mut(&instance)
            .and_then(|entry| entry.screens.get_mut(&region))
            .filter(|screen| announced.contains(&screen.request.screen))
        else {
            return Vec::new();
        };
        vec![AppCall::Input(be_sdk_api::InputBatch {
            screen: screen.request.screen,
            every_sample: false,
            events: vec![be_sdk_api::Input::Back(gesture).into()],
            dismissed: Vec::new(),
        })]
    }

    pub(super) fn intercepted(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        press: Option<beui::KeyPress>,
        modifiers: beui::Modifiers,
    ) -> Vec<AppCall> {
        let announced = &self.announced;
        let Some(screen) = self
            .entries
            .get_mut(&instance)
            .and_then(|entry| entry.screens.get_mut(&region))
            .filter(|screen| announced.contains(&screen.request.screen))
            .filter(|screen| press.is_none() || !screen.input.focused())
        else {
            return Vec::new();
        };
        let events = screen.input.intercepted(press, modifiers);
        if events.is_empty() {
            return Vec::new();
        }
        vec![AppCall::Input(be_sdk_api::InputBatch {
            screen: screen.request.screen,
            every_sample: false,
            events,
            dismissed: Vec::new(),
        })]
    }

    pub(super) fn intercepted_tap(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        key: beui::Key,
    ) -> Vec<AppCall> {
        let announced = &self.announced;
        let Some(screen) = self
            .entries
            .get(&instance)
            .and_then(|entry| entry.screens.get(&region))
            .filter(|screen| announced.contains(&screen.request.screen))
            .filter(|screen| !screen.input.focused())
        else {
            return Vec::new();
        };
        if key == beui::Key::Unidentified {
            return Vec::new();
        }
        vec![AppCall::Input(be_sdk_api::InputBatch {
            screen: screen.request.screen,
            every_sample: false,
            events: vec![be_sdk_api::Input::InterceptedTap(key).into()],
            dismissed: Vec::new(),
        })]
    }

    pub(super) fn has_keyboard(&self, instance: EditorInstanceId, region: ViewId) -> bool {
        self.entries
            .get(&instance)
            .and_then(|entry| entry.screens.get(&region))
            .is_some_and(|screen| screen.input.focused())
    }

    pub(super) fn mounted(&self, instance: EditorInstanceId, region: ViewId) -> bool {
        self.entries
            .get(&instance)
            .and_then(|entry| entry.screens.get(&region))
            .is_some_and(|screen| screen.mounted > 0)
    }

    pub(super) fn view_placement(
        &self,
        instance: EditorInstanceId,
        view: ViewId,
    ) -> Option<ViewPlacement> {
        Some(
            self.entries
                .get(&instance)?
                .screens
                .get(&view)?
                .request
                .placement,
        )
    }

    fn screen_mut(&mut self, instance: EditorInstanceId, region: ViewId) -> Option<&mut Screen> {
        self.entries
            .get_mut(&instance)
            .and_then(|entry| entry.screens.get_mut(&region))
    }

    pub(super) fn forward(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        input: &beui::ForwardedInput,
        aim: &dyn Fn(Option<beui::Over>, beui::Pos2) -> beui::Aim,
        target: &dyn Fn(beui::NodeId) -> Option<(EditorInstanceId, ViewId)>,
    ) -> (Vec<Outbound>, bool) {
        let screens: Vec<(EditorInstanceId, ViewId, ScreenId)> = self
            .entries
            .iter()
            .flat_map(|(instance, entry)| {
                entry
                    .screens
                    .iter()
                    .filter(|(_, screen)| self.announced.contains(&screen.request.screen))
                    .map(|(region, screen)| (*instance, *region, screen.request.screen))
            })
            .collect();
        let screen_of = |node: beui::NodeId| {
            let (instance, region) = target(node)?;
            screens
                .iter()
                .find(|(held, at, _)| *held == instance && *at == region)
                .map(|(_, _, screen)| *screen)
        };
        let Some(screen) = self
            .entries
            .get_mut(&instance)
            .and_then(|entry| entry.screens.get_mut(&region))
        else {
            return (Vec::new(), false);
        };
        let id = screen.request.screen;
        let pressed = input
            .pointer_events()
            .any(|event| matches!(event.phase, beui::PointerPhase::Down(_)));
        let escaped = input.focused
            && input
                .inputs()
                .filter_map(beui::Event::press)
                .any(|press| press.key == beui::Key::Escape && press.pressed);
        let zoom = match screen.request.metrics.logical.x > 0.0 && !screen.request.fit {
            true => input.rect.width() / screen.request.metrics.logical.x,
            false => 1.0,
        };
        let every_sample = screen.window.every_sample;
        let mut messages: Vec<Outbound> = screen
            .input
            .forward(input, id, zoom, every_sample, aim, &screen_of)
            .into_iter()
            .map(Outbound::from)
            .collect();
        let files = super::input::file_drop(input, screen.dragging == Some(DragKind::Files));
        messages.extend(self.drag(instance, region, DragKind::Files, files));
        // A press in the placer takes its active children back, keyboard and frame; an Escape it
        // does not handle takes back only the frame a child took over: the keyboard stays where
        // it is, as under a root (be-sdk-root's `Children::revoke`).
        let revoked = pressed && input.hovered && self.revoke_active(instance, region);
        let framed_back = escaped && self.revoke_frame_children(instance, region);
        (messages, revoked || framed_back)
    }

    pub(super) fn shown_anchored(
        &self,
        instance: EditorInstanceId,
        region: ViewId,
    ) -> Vec<HostAnchored> {
        self.entries
            .get(&instance)
            .and_then(|entry| {
                let root = entry.screens.get(&region)?;
                Some(host_anchored(root, &entry.anchored, region))
            })
            .unwrap_or_default()
    }

    pub(super) fn adopt_anchored(&mut self, reports: &[FrameReport], layout: &ScreenLayout) {
        for report in reports {
            let Some(placement) = report.anchored else {
                continue;
            };
            let Some(placed) = layout.placement(report.screen).copied() else {
                continue;
            };
            let Some(entry) = self.entries.get_mut(&placed.instance) else {
                continue;
            };
            if let Some(held) = entry
                .anchored
                .iter_mut()
                .find(|held| held.screen.request.screen == report.screen)
            {
                held.placement = placement;
                held.surface = placed.surface;
                continue;
            }
            let root = match entry
                .anchored
                .iter()
                .find(|held| held.view == placement.parent)
            {
                Some(parent) => parent.root,
                None if entry.screens.contains_key(&placement.parent) => placement.parent,
                None => continue,
            };
            if placed.view == root
                || entry.screens.contains_key(&placed.view)
                || entry.anchored.iter().any(|held| held.view == placed.view)
            {
                continue;
            }
            let size = placement.rect.size();
            let opened = LAYERS_OPENED.with(|opened| {
                opened.set(opened.get() + 1);
                opened.get()
            });
            entry.anchored.push(AnchoredScreen {
                view: placed.view,
                root,
                opened,
                placement,
                surface: placed.surface,
                screen: Screen::new(
                    ScreenRequest {
                        screen: report.screen,
                        instance: placed.instance,
                        view: placed.view,
                        placement: ViewPlacement::Anchored,
                        metrics: viewport_metrics(
                            size,
                            Rect::from_min_size(beui::Pos2::ZERO, size),
                            placed.scale_factor(),
                            placed.raster(),
                        ),
                        frame: None,
                        windows: false,
                        host_place: None,
                        origin: None,
                        docked: false,
                        anchor_space: None,
                        fit: false,
                    },
                    0,
                    &self.heard,
                ),
            });
        }
    }

    pub(super) fn keep_anchored(&mut self, layout: &ScreenLayout) {
        for (instance, entry) in &mut self.entries {
            entry.anchored.retain_mut(|held| {
                let Some(placed) = layout.placement(held.screen.request.screen) else {
                    return false;
                };
                held.surface = placed.surface;
                placed.instance == *instance && placed.view == held.view
            });
            let screens = &entry.screens;
            let mut kept: Vec<ViewId> = Vec::new();
            entry.anchored.retain(|held| {
                let hangs = screens.contains_key(&held.root)
                    && (held.placement.parent == held.root
                        || kept.contains(&held.placement.parent));
                if hangs {
                    kept.push(held.view);
                }
                hangs
            });
        }
    }

    pub(super) fn anchored_views(
        &self,
        instance: EditorInstanceId,
        region: ViewId,
    ) -> Vec<(ViewId, Rect, Rect)> {
        self.shown_anchored(instance, region)
            .into_iter()
            .map(|layer| (layer.id, layer.rect, layer.bounds))
            .collect()
    }

    fn view_focused(&self, instance: EditorInstanceId, view: ViewId) -> bool {
        let Some(entry) = self.entries.get(&instance) else {
            return false;
        };
        if let Some(screen) = entry.screens.get(&view) {
            return screen.input.focused();
        }
        entry
            .anchored
            .iter()
            .find(|held| held.view == view)
            .and_then(|held| entry.screens.get(&held.root))
            .is_some_and(|root| root.input.focused())
    }

    pub(super) fn is_anchored_screen(&self, screen: ScreenId) -> bool {
        self.entries.values().any(|entry| {
            entry
                .anchored
                .iter()
                .any(|held| held.screen.request.screen == screen)
        })
    }

    fn any_screen(&self, instance: EditorInstanceId, view: ViewId) -> Option<&Screen> {
        let entry = self.entries.get(&instance)?;
        entry.screens.get(&view).or_else(|| {
            entry
                .anchored
                .iter()
                .find(|held| held.view == view)
                .map(|held| &held.screen)
        })
    }

    fn any_screen_mut(&mut self, instance: EditorInstanceId, view: ViewId) -> Option<&mut Screen> {
        let entry = self.entries.get_mut(&instance)?;
        match entry.screens.get_mut(&view) {
            Some(screen) => Some(screen),
            None => entry
                .anchored
                .iter_mut()
                .find(|held| held.view == view)
                .map(|held| &mut held.screen),
        }
    }

    pub(super) fn forward_anchored(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        layer: ViewId,
        input: &beui::ForwardedInput,
    ) -> Vec<Outbound> {
        let Some(rect) = self
            .shown_anchored(instance, region)
            .into_iter()
            .find(|held| held.id == layer)
            .map(|held| held.rect)
        else {
            return Vec::new();
        };
        let Some(screen) = self
            .entries
            .get_mut(&instance)
            .and_then(|entry| entry.anchored.iter_mut().find(|held| held.view == layer))
            .map(|held| &mut held.screen)
        else {
            return Vec::new();
        };
        let events = input
            .events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    beui::Forwarded::Pointer { .. } | beui::Forwarded::Left
                )
            })
            .cloned()
            .collect();
        let input = beui::ForwardedInput {
            events,
            rect,
            focused: false,
            ..input.clone()
        };
        let every_sample = screen.window.every_sample;
        let id = screen.request.screen;
        screen
            .input
            .forward(
                &input,
                id,
                1.0,
                every_sample,
                &|_, _| beui::Aim::Own,
                &|_| None,
            )
            .into_iter()
            .map(Outbound::from)
            .collect()
    }

    pub(super) fn dismiss_anchored_views(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        dismissed: Vec<ViewId>,
    ) -> Vec<Outbound> {
        let announced = &self.announced;
        let Some(screen) = self
            .entries
            .get(&instance)
            .and_then(|entry| entry.screens.get(&region))
            .filter(|screen| announced.contains(&screen.request.screen))
        else {
            return Vec::new();
        };
        let open: Vec<ViewId> = self
            .entries
            .get(&instance)
            .map(|entry| {
                entry
                    .anchored
                    .iter()
                    .filter(|held| held.root == region)
                    .map(|held| held.view)
                    .collect()
            })
            .unwrap_or_default();
        let dismissed: Vec<ViewId> = dismissed
            .into_iter()
            .filter(|id| open.contains(id))
            .collect();
        if dismissed.is_empty() {
            return Vec::new();
        }
        vec![Outbound::from(AppCall::Input(be_sdk_api::InputBatch {
            screen: screen.request.screen,
            every_sample: false,
            events: Vec::new(),
            dismissed,
        }))]
    }

    pub(super) fn hold(&mut self, instance: EditorInstanceId, region: ViewId) {
        if let Some(screen) = self
            .entries
            .get_mut(&instance)
            .and_then(|entry| entry.screens.get_mut(&region))
        {
            screen.holding = true;
        }
    }

    pub(super) fn held(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        rect: Option<Rect>,
        clip: Rect,
        drawn: Option<((u32, u32), f32)>,
    ) -> Option<Held> {
        let screen = self
            .entries
            .get_mut(&instance)
            .and_then(|entry| entry.screens.get_mut(&region))?;
        let stale = drawn
            .filter(|(drawn, finer)| {
                *drawn != super::input::requested_at(&screen.request.metrics, *finer)
            })
            .map(|(drawn, _)| drawn);
        if screen.holding
            && let (Some(drawn), Some((rect, _))) = (stale, screen.presented)
        {
            return Some(Held { rect, drawn });
        }
        screen.holding = false;
        if let Some(rect) = rect {
            screen.presented = Some((rect, clip));
        }
        None
    }

    pub(super) fn set_view(&mut self, instance: EditorInstanceId, view: EditorView) {
        if let Some(entry) = self.entries.get_mut(&instance) {
            entry.view = Some(view);
        }
    }

    pub(super) fn presenting(&self, instance: EditorInstanceId) -> bool {
        self.entries
            .get(&instance)
            .is_some_and(|entry| entry.presenting)
    }

    pub(super) fn set_presenting(&mut self, instance: EditorInstanceId, presenting: bool) -> bool {
        let Some(entry) = self.entries.get_mut(&instance) else {
            return false;
        };
        let changed = entry.presenting != presenting;
        entry.presenting = presenting;
        changed
    }

    pub(super) fn set_presented(&mut self, instance: EditorInstanceId, presented: bool) -> bool {
        let Some(entry) = self.entries.get_mut(&instance) else {
            return false;
        };
        let changed = entry.presented != presented;
        entry.presented = presented;
        changed
    }

    pub(super) fn assigned_size(&self, instance: EditorInstanceId) -> Option<Vec2> {
        self.entries.get(&instance)?.reported_size
    }

    pub(super) fn resized(&mut self, instance: EditorInstanceId, size: Vec2) -> Vec<Outbound> {
        let Some(entry) = self.entries.get_mut(&instance) else {
            return Vec::new();
        };
        if entry.reported_size.is_some_and(|reported| {
            (reported.x - size.x).abs() < 0.01 && (reported.y - size.y).abs() < 0.01
        }) {
            return Vec::new();
        }
        entry.reported_size = Some(size);
        vec![Outbound::Event(
            instance,
            EditorEvent::Resized(Vec2 {
                x: size.x,
                y: size.y,
            }),
        )]
    }

    pub(super) fn menu(&self, instance: EditorInstanceId) -> Vec<be_sdk_api::MenuEntry> {
        self.entries
            .get(&instance)
            .and_then(|entry| {
                entry
                    .menus
                    .get(&self.content_view(instance))
                    .or_else(|| entry.menus.get(&ViewId::MAIN))
                    .cloned()
            })
            .unwrap_or_default()
    }

    pub(super) fn menu_pick(
        &mut self,
        instance: EditorInstanceId,
        id: String,
        anchor: Option<Rect>,
    ) -> Vec<Outbound> {
        if !self.entries.contains_key(&instance) {
            return Vec::new();
        }
        self.note_menu_pick(instance);
        let view = entry_menu_holds(self, instance).unwrap_or(ViewId::MAIN);
        vec![Outbound::Event(
            instance,
            EditorEvent::MenuPick(MenuChoice { view, id, anchor }),
        )]
    }

    pub(super) fn report_creation(
        &mut self,
        instance: EditorInstanceId,
        client_id: Uuid,
        block_types: &Arc<crate::AppCatalog>,
        role: InstanceRole,
    ) -> bool {
        self.connect(client_id);
        if self.block_types.is_none() {
            self.block_types = Some(Arc::clone(block_types));
        }
        self.take_in(instance, role).opened
    }

    pub(super) fn report_artifact(
        &mut self,
        instance: EditorInstanceId,
        client_id: Uuid,
        block_types: &Arc<crate::AppCatalog>,
        editor: Uuid,
        block: EditorBlock,
        source: Uuid,
        exporter: &str,
        data: &[u8],
        resync: bool,
    ) -> Vec<Outbound> {
        self.connect(client_id);
        if self.block_types.is_none() {
            self.block_types = Some(Arc::clone(block_types));
        }
        let role = InstanceRole::Artifact(editor, block, source);
        self.serving
            .blocks
            .entry(instance)
            .or_insert_with(|| InstanceBlocks::new(role));
        let entry = self.entries.entry(instance).or_insert_with(|| {
            let mut entry = Instance::new(role);
            entry.artifact.exporter = exporter.to_owned();
            entry.artifact.data = data.to_vec();
            entry
        });
        if entry.artifact.data == data && !resync {
            return Vec::new();
        }
        entry.artifact.data = data.to_vec();
        entry.artifact.draft = None;
        if !entry.opened {
            return Vec::new();
        }
        vec![Outbound::Event(
            instance,
            EditorEvent::ArtifactSettings(data.to_vec()),
        )]
    }

    pub(super) fn artifact_description(
        &self,
        instance: EditorInstanceId,
    ) -> Option<ArtifactDescription> {
        self.entries.get(&instance)?.artifact.description.clone()
    }

    pub(super) fn artifact_failure(&self, instance: EditorInstanceId) -> Option<String> {
        self.entries.get(&instance)?.artifact.failure.clone()
    }

    /// Gives the instance `instance`, opened as an artifact, the exporter that makes it and the
    /// settings it was made with, which it opens with (`OpeningKind::Artifact`).
    pub(super) fn seed_artifact(
        &mut self,
        instance: EditorInstanceId,
        exporter: &str,
        data: &[u8],
    ) {
        if let Some(entry) = self.entries.get_mut(&instance) {
            entry.artifact.exporter = exporter.to_owned();
            entry.artifact.data = data.to_vec();
        }
    }

    pub(super) fn artifact_draft(&self, instance: EditorInstanceId) -> Option<Vec<u8>> {
        self.entries.get(&instance)?.artifact.draft.clone()
    }

    pub(super) fn regenerate_artifact(
        &mut self,
        instance: EditorInstanceId,
        data: &[u8],
    ) -> Vec<Outbound> {
        let Some(_) = self.entries.get(&instance) else {
            return Vec::new();
        };
        vec![Outbound::Editor(
            instance,
            EditorCall::RegenerateArtifact(data.to_vec()),
        )]
    }

    pub(super) fn allow_network(&mut self, hosts: Vec<String>) {
        self.serving.network = hosts;
    }

    pub(super) fn allow_sharing(&mut self, allowed: bool) {
        self.serving.sharing = allowed;
    }

    pub(super) fn allow_block_agents(&mut self, allowed: bool) {
        self.serving.block_agents = allowed;
    }

    pub(super) fn set_app_id(&mut self, app_id: String) {
        self.serving.app_id = app_id;
    }

    /// Forgets what the old run had of its instances when the app restarts (`Runtime::restart`),
    /// so the new run is sent their content, blocks, keyboard focus and children's statuses
    /// again. What they described goes in `Run::restart` (`Descriptions`).
    /// Opens an editor again as a Join member (`opening-kind.join`, no content) once its
    /// block's access fell to Join, or as an ordinary editor once it rose from it: closed at the
    /// app if it was open there, with all an app's close ends (its services, waiting
    /// messages, early shows, the screens it announced) forgotten, as `remove` forgets them,
    /// but the instance kept, so the next pass opens it again.
    fn switch_kind(&mut self, instance: EditorInstanceId) -> Vec<Outbound> {
        let Some(entry) = self.entries.get(&instance) else {
            return Vec::new();
        };
        let InstanceRole::Editor(_, block) = entry.role else {
            return Vec::new();
        };
        let joined = be_host_stack::access(block.id) == be_block_graph::Access::Join;
        if self
            .serving
            .blocks
            .get(&instance)
            .is_none_or(|blocks| joined == blocks.joined)
        {
            return Vec::new();
        }
        let was_open = entry.opened;
        let mut closed = Vec::new();
        if was_open {
            closed.push(Outbound::Close(instance));
            self.withdraw_all(instance);
            self.waiting.remove(&instance);
            self.serving.early_shows.remove(&instance);
            self.serving.owners.retain(|_, owner| *owner != instance);
        }
        let (Some(entry), Some(blocks)) = (
            self.entries.get_mut(&instance),
            self.serving.blocks.get_mut(&instance),
        ) else {
            return closed;
        };
        if was_open {
            for screen in entry.screens.values() {
                self.announced.remove(&screen.request.screen);
            }
            forget_opened(&self.serving.app_id, &self.heard, instance, entry, blocks);
        }
        let shown = blocks.shown_on(block.id);
        if let Some(link) = blocks.content.as_mut() {
            link.detach(instance, &self.serving.app_id, block.id, &shown);
        }
        blocks.shown.retain(|(on, _)| *on != block.id);
        blocks.joined = joined;
        blocks.content = match joined {
            true => None,
            false => own_content_type(block).map(ContentLink::new),
        };
        closed
    }

    pub(super) fn reopen(&mut self) {
        self.heard.forget();
        self.program_editors.again();
        self.announced.clear();
        for (instance, entry) in &mut self.entries {
            if let Some(blocks) = self.serving.blocks.get_mut(instance) {
                forget_opened(&self.serving.app_id, &self.heard, *instance, entry, blocks);
            }
        }
        self.forget_services();
        self.serving.owners.clear();
        self.serving.accepted.clear();
        self.serving.epoch += 1;
    }

    pub(super) fn next_screens(&mut self, pass: u64) -> NextScreens {
        // be-host's frame takes the stack's updates before the runtime's pass; a test that runs
        // passes with no host takes them here as that frame would. Otherwise the test's stack
        // takes them on a thread of its own, which applies what the worker did before it tells
        // the watchers of it, and a pass between the two reads it without hearing of it.
        #[cfg(test)]
        be_host_stack::take_updates_in_frame();
        let client = self
            .connection
            .as_ref()
            .map(|connection| connection.client_id)
            .map(|client_id| (client_id, be_host_stack::identity().unwrap_or_default()));
        let mut instances: Vec<_> = self.entries.keys().copied().collect();
        instances.sort_by_key(|instance| instance.0);
        let focus = self.focus.clone();
        let changes = self.stack_changes.take();
        self.touch(&changes);
        let graph_moved = changes.graph;
        if graph_moved {
            self.settle_openings();
        }
        let contacts_moved = changes.contacts;
        // What each joined block's host channel did, taken once in this pass for every editor
        // that joins it.
        let mut channel_news: HashMap<Uuid, Vec<be_sdk_api::blocks::ChannelEvent>> =
            HashMap::default();
        let mut opened = Vec::new();
        let mut screens = Vec::new();
        let forwarded = self.forwarded;
        self.serving.relaying.clear();
        if let Some(block_types) = &self.block_types
            && let Some(program_editors) = self.program_editors.take()
        {
            let debug_templates = block_types.debug_templates.clone();
            let mut block_types = block_types.catalog.clone();
            block_types.editors.extend(program_editors);
            opened.push(Outbound::App(AppCall::BlockTypes(block_types)));
            opened.push(Outbound::App(AppCall::DebugTemplates(debug_templates)));
        }
        // An editor whose block's access crossed between Join and View opens again as the
        // other kind: closed at the app first, once, before anything else is sent it.
        for instance in &instances {
            opened.extend(self.switch_kind(*instance));
        }
        for instance in instances {
            let scope = self.scope(instance);
            let (Some(entry), Some(blocks)) = (
                self.entries.get_mut(&instance),
                self.serving.blocks.get_mut(&instance),
            ) else {
                continue;
            };
            if let InstanceRole::Editor(_, block) = entry.role {
                be_host_stack::want_channel(
                    be_host_stack::Owner::Editor(instance.0),
                    blocks.joined.then_some(block.id),
                );
            }
            be_host_stack::want(be_host_stack::Owner::Editor(instance.0), blocks.wants());
            be_host_stack::want_searches(
                be_host_stack::Owner::Editor(instance.0),
                blocks.search_asks(),
            );
            be_host_stack::want_versions(
                be_host_stack::Owner::Editor(instance.0),
                blocks.versions_wanted(),
            );
            let docked = super::docks::docked(instance);
            let mut regions: Vec<_> = entry
                .screens
                .values()
                .filter_map(|screen| {
                    let shown = (screen.mounted > 0 || screen.last_seen >= pass)
                        && screen.request.metrics.pixel_width > 0
                        && screen.request.metrics.pixel_height > 0;
                    let frame = screen.request.view.is_main();
                    let mut request = screen.request.clone();
                    request.docked = frame && docked;
                    match (shown, screen.kept) {
                        (true, _) => Some(request),
                        (false, Some(kept)) if request.docked => Some(ScreenRequest {
                            metrics: kept,
                            ..request
                        }),
                        (false, _) => None,
                    }
                })
                .collect();
            // A window or dock view the app is no longer asked to draw is gone from the app's
            // views, which forget what they described then and send it again if shown again.
            entry.actions.retain(|view, _| {
                view.is_main()
                    || regions.iter().any(|request| request.view == *view)
                    || entry.anchored.iter().any(|held| held.view == *view)
            });
            if regions.is_empty() && matches!(entry.role, InstanceRole::Editor(..)) && !forwarded {
                continue;
            }
            regions.sort_by_key(|request| request.screen.0);
            let Some((client_id, (account, organization))) = client else {
                continue;
            };
            let client_id = client_id.into_bytes();
            let fresh = !entry.opened;
            if !entry.opened {
                entry.opened = true;
                let account_id = account.into_bytes();
                let organization_id = organization.into_bytes();
                let (editor, kind) = match entry.role {
                    InstanceRole::Editor(editor, block) if blocks.joined => {
                        entry.reported_editable = Some(false);
                        (
                            editor,
                            OpeningKind::Join(OpenJoin {
                                block_id: block.id.into_bytes(),
                                block_type: block.block_type.into_bytes(),
                                page_origin: page_origin(),
                                host_palette: crate::host_draws_palette(),
                            }),
                        )
                    }
                    InstanceRole::Editor(editor, block) => (
                        editor,
                        OpeningKind::Block(OpenBlock {
                            block_id: block.id.into_bytes(),
                            block_type: block.block_type.into_bytes(),
                            view_block: block.view_block.map(Uuid::into_bytes),
                            editable: {
                                let editable = be_host_stack::access(block.id).can_edit();
                                entry.reported_editable = Some(editable);
                                editable
                            },
                            page_origin: page_origin(),
                            host_palette: crate::host_draws_palette(),
                        }),
                    ),
                    InstanceRole::Host(host, block) => (
                        host,
                        OpeningKind::Host(OpenHost {
                            block_id: block.id.into_bytes(),
                            block_type: block.block_type.into_bytes(),
                            editable: {
                                let editable = be_host_stack::access(block.id).can_edit();
                                entry.reported_editable = Some(editable);
                                editable
                            },
                        }),
                    ),
                    InstanceRole::Picker(editor) => {
                        let picker = super::picker_request(instance).unwrap_or_default();
                        (
                            editor,
                            OpeningKind::Picker(OpenPicker {
                                filter: picker.filter,
                                parent: picker.parent,
                                sheet: picker.sheet,
                            }),
                        )
                    }
                    InstanceRole::Rename(editor, block, sheet) => (
                        editor,
                        OpeningKind::Rename(OpenRename {
                            block_id: block.into_bytes(),
                            sheet,
                        }),
                    ),
                    InstanceRole::Creation(editor, template) => (
                        editor,
                        OpeningKind::Creation(OpenCreation {
                            template: template.to_owned(),
                        }),
                    ),
                    InstanceRole::Artifact(editor, block, source) => (
                        editor,
                        OpeningKind::Artifact(OpenArtifact {
                            block_id: block.id.into_bytes(),
                            block_type: block.block_type.into_bytes(),
                            source: source.into_bytes(),
                            exporter: entry.artifact.exporter.clone(),
                            data: entry.artifact.data.clone(),
                        }),
                    ),
                    InstanceRole::Export(editor, block) => (
                        editor,
                        OpeningKind::Export(OpenExport {
                            block_id: block.id.into_bytes(),
                            block_type: block.block_type.into_bytes(),
                            // Asked before it is placed (`AppPicker::export`), and forgotten
                            // only as it closes.
                            request: super::export_request(instance)
                                .expect("an Export dialog instance is told what it runs"),
                        }),
                    ),
                };
                opened.push(Outbound::Open(Box::new(Opening {
                    instance,
                    editor: editor.into_bytes(),
                    account_id,
                    organization_id,
                    client_id,
                    offers_share: !be_host_stack::is_local(),
                    kind,
                })));
                let mut statuses: Vec<_> = entry
                    .screens
                    .values()
                    .flat_map(|screen| screen.reported_statuses.values().cloned())
                    .chain(
                        entry
                            .forwarded_statuses
                            .values()
                            .flat_map(|reported| reported.values().cloned()),
                    )
                    .collect();
                statuses.sort_by_key(|status| status.child.0);
                if !statuses.is_empty() {
                    opened.push(Outbound::Editor(
                        instance,
                        EditorCall::ChildStatuses(statuses),
                    ));
                }
                let visible = presence_wanted(instance);
                if visible && entry.presence_visible != Some(true) {
                    entry.presence_visible = Some(true);
                    opened.push(Outbound::Event(instance, EditorEvent::Presence(visible)));
                }
            }
            opened.append(&mut entry.deferred);
            self.serving.relaying.insert(instance);
            let stale = std::mem::take(&mut blocks.stale);
            if stale || graph_moved {
                blocks.reattach(instance);
            }
            if let InstanceRole::Editor(_, block) = entry.role
                && (stale || graph_moved)
            {
                let editable = be_host_stack::access(block.id).can_edit();
                if entry.reported_editable != Some(editable) {
                    entry.reported_editable = Some(editable);
                    opened.push(Outbound::Event(
                        instance,
                        EditorEvent::SetEditable(editable),
                    ));
                }
            }
            // A host component hears its block's host channel members come, speak and go
            // (guides/blocks/hosted.md, "Hosting"), as the stack admits them.
            // Taken on every pass it reaches, so news queued while it was skipped (no
            // connection yet) waits for it rather than being passed over.
            if let InstanceRole::Host(_, block) = entry.role {
                for event in be_host_stack::take_member_events(block.id) {
                    opened.push(Outbound::Event(instance, EditorEvent::Member(event)));
                }
            }
            // An editor hears whether this device hosts its block, once it is anything but `no`
            // and whenever it changes after.
            if let InstanceRole::Editor(_, block) = entry.role {
                let hosting = hosting_of(block.id);
                let told = entry
                    .reported_hosting
                    .unwrap_or(be_sdk_api::blocks::HostingHere::No);
                if told != hosting {
                    entry.reported_hosting = Some(hosting);
                    opened.push(Outbound::Event(instance, EditorEvent::Hosting(hosting)));
                }
            }
            // A Join member hears its block's host channel open, close and carry what the host
            // says; one just opened hears first who hosts now.
            if let InstanceRole::Editor(_, block) = entry.role
                && blocks.joined
            {
                if fresh && let Some(host) = be_host_stack::channel_host(block.id) {
                    opened.push(Outbound::Event(
                        instance,
                        EditorEvent::Channel(be_sdk_api::blocks::ChannelEvent::Open(
                            host.into_bytes(),
                        )),
                    ));
                }
                let events = channel_news
                    .entry(block.id)
                    .or_insert_with(|| be_host_stack::take_channel_events(block.id));
                for event in events.iter() {
                    opened.push(Outbound::Event(
                        instance,
                        EditorEvent::Channel(event.clone()),
                    ));
                }
            }
            blocks.offer_blocks(scope);
            blocks.offer_searches(scope);
            if stale {
                blocks.offer_version();
            }
            if stale || graph_moved || contacts_moved {
                blocks.offer_members(
                    instance,
                    self.serving.epoch,
                    &self.serving.mail.names_reads.1,
                );
            }
            if stale || graph_moved {
                blocks.offer_histories();
                let mut heads = Vec::new();
                blocks.heads.request(
                    instance,
                    self.serving.epoch,
                    &self.serving.mail.head_reads.1,
                    |block, head| {
                        heads.push((block, head));
                    },
                );
                for (block, head) in heads {
                    blocks.held.offer(Subject::Head(block), &head_value(head));
                }
            }
            if stale || graph_moved {
                blocks.name_content();
            }
            if entry.reported_focus.as_ref() != Some(&focus) {
                entry.reported_focus = Some(focus.clone());
                let (block_id, block_type) = match focus.block {
                    Some((block_id, block_type)) => {
                        (Some(block_id.into_bytes()), block_type.into_bytes())
                    }
                    None => (None, [0; 16]),
                };
                opened.push(Outbound::Event(
                    instance,
                    EditorEvent::FocusChanged(be_sdk_api::shell_types::Focus {
                        block_id,
                        block_type,
                        editor: focus.editor.map(Uuid::into_bytes),
                        via: focus.via.iter().map(|id| id.into_bytes()).collect(),
                    }),
                ));
            }
            let presenting = entry.presenting || entry.presented;
            if presenting != entry.reported_presenting {
                entry.reported_presenting = presenting;
                opened.push(Outbound::Event(
                    instance,
                    EditorEvent::PresentingChanged(presenting),
                ));
            }
            let mut reported = Vec::new();
            entry.published.report(
                instance,
                self.outside.shell == Some(instance),
                &self.published,
                &mut reported,
            );
            opened.extend(reported);
            if entry.view != entry.reported_view {
                entry.reported_view = entry.view;
                if let Some(view) = entry.view {
                    opened.push(Outbound::Event(
                        instance,
                        EditorEvent::ViewChanged(be_sdk_api::ViewFrame {
                            view: view.rect,
                            scale: view.scale,
                        }),
                    ));
                }
            }
            screens.extend(regions);
        }
        NextScreens { opened, screens }
    }

    pub(super) fn configure(&mut self, messages: &[Outbound]) -> Option<AppCall> {
        let configures = messages.iter().any(|message| {
            matches!(
                message,
                Outbound::App(AppCall::Screens(_))
                    | Outbound::Event(_, EditorEvent::ViewChanged(_))
            )
        });
        if !configures {
            return None;
        }
        self.serial += 1;
        let serial = self.serial;
        for message in messages {
            match message {
                Outbound::App(AppCall::Screens(screens)) => {
                    for request in screens {
                        if let Some(screen) = self.screen_by_id(request.screen) {
                            screen.scales.push(serial, request.metrics.scale_factor);
                            screen.spaces.push(
                                serial,
                                request
                                    .anchor_space
                                    .map(|layers| (layers, request.metrics.raster)),
                            );
                        }
                    }
                }
                Outbound::Event(instance, EditorEvent::ViewChanged(frame)) => {
                    if let Some(entry) = self.entries.get_mut(instance) {
                        entry.views.push(
                            serial,
                            EditorView {
                                rect: frame.view,
                                scale: frame.scale,
                            },
                        );
                    }
                }
                _ => {}
            }
        }
        Some(AppCall::Configure(serial))
    }

    pub(super) fn serial(&self) -> u64 {
        self.serial
    }

    fn screen_by_id(&mut self, screen: ScreenId) -> Option<&mut Screen> {
        self.entries
            .values_mut()
            .flat_map(|entry| entry.screens.values_mut())
            .find(|placed| placed.request.screen == screen)
    }

    pub(super) fn confirm(&mut self, serial: u64, held: &HashSet<ScreenId>) -> bool {
        let mut changed = false;
        for entry in self.entries.values_mut() {
            for screen in entry.screens.values_mut() {
                if !held.contains(&screen.request.screen) && screen.serial != serial {
                    changed = true;
                    screen.serial = serial;
                }
            }
        }
        self.forget_confirmed();
        changed
    }

    pub(super) fn laid(&mut self, serial: u64, screens: &HashSet<ScreenId>) {
        for screen in screens {
            if let Some(screen) = self.screen_by_id(*screen) {
                screen.serial = screen.serial.max(serial);
            }
        }
        self.forget_confirmed();
    }

    fn forget_confirmed(&mut self) {
        for entry in self.entries.values_mut() {
            let oldest = entry.screens.values().map(|screen| screen.serial).min();
            for screen in entry.screens.values_mut() {
                screen.scales.confirm(screen.serial);
                screen.spaces.confirm(screen.serial);
            }
            if let Some(oldest) = oldest {
                entry.views.confirm(oldest);
            }
        }
    }

    pub(super) fn set_view_sizes(&mut self, sizes: Vec<ViewSize>) -> bool {
        let mut changed = false;
        for size in sizes {
            let used = size.logical;
            for entry in self.entries.values_mut() {
                let Some(screen) = entry
                    .screens
                    .values_mut()
                    .find(|placed| placed.request.screen == size.screen)
                else {
                    continue;
                };
                changed |= screen.used != Some(used);
                screen.used = Some(used);
                if screen.request.fit {
                    changed |= entry.intrinsic != Some(used);
                    entry.intrinsic = Some(used);
                }
            }
        }
        changed
    }

    pub(super) fn fits(&self, instance: EditorInstanceId, view: ViewId) -> bool {
        self.entries
            .get(&instance)
            .and_then(|entry| entry.screens.get(&view))
            .is_some_and(|screen| screen.request.fit)
    }

    pub(super) fn set_windows(&mut self, windows: Vec<ScreenWindow>) -> bool {
        let mut changed = false;
        for ScreenWindow { screen, window } in windows {
            if let Some(screen) = self.screen_by_id(screen) {
                changed |= screen.window != window;
                screen.window = window;
            }
        }
        changed
    }

    pub(super) fn drag(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        kind: DragKind,
        event: Option<DragEvent>,
    ) -> Vec<Outbound> {
        let Some(entry) = self.entries.get_mut(&instance) else {
            return Vec::new();
        };
        let Some(screen) = entry.screens.get_mut(&region) else {
            return Vec::new();
        };
        match event {
            Some(event) => {
                screen.dragging = (!event.dropped).then_some(kind);
                if event.dropped {
                    entry.drag_accepted = false;
                }
                vec![Outbound::Event(
                    instance,
                    EditorEvent::Drag(Some(be_sdk_api::shell_types::DragOver {
                        view: region,
                        pos: event.position,
                        items: event.items,
                        action: event.action,
                        dropped: event.dropped,
                    })),
                )]
            }
            None if screen.dragging == Some(kind) => {
                screen.dragging = None;
                entry.drag_accepted = false;
                vec![Outbound::Event(instance, EditorEvent::Drag(None))]
            }
            None => Vec::new(),
        }
    }

    pub(super) fn dragging(&self, instance: EditorInstanceId, region: ViewId) -> bool {
        self.entries
            .get(&instance)
            .and_then(|entry| entry.screens.get(&region))
            .is_some_and(|screen| screen.dragging.is_some())
    }

    pub(super) fn drag_accepted(&self, instance: EditorInstanceId) -> bool {
        self.entries
            .get(&instance)
            .is_some_and(|entry| entry.drag_accepted)
    }

    pub(super) fn set_children(&mut self, placements: ChildPlacements) -> bool {
        let ChildPlacements {
            instance,
            view: region,
            children,
            occluders,
        } = placements;
        let Some(screen) = self.any_screen_mut(instance, region) else {
            return false;
        };
        screen.revoked.retain(|child| {
            children
                .iter()
                .any(|placement| placement.child == *child && placement.mode == ChildMode::Active)
        });
        screen.frame_revoked.retain(|child| {
            children.iter().any(|placement| {
                placement.child == *child
                    && matches!(placement.mode, ChildMode::Active | ChildMode::Live)
            })
        });
        let table = ChildTable {
            children,
            occluders,
        };
        let changed = screen.children != table;
        screen.children = table;
        changed
    }

    /// Hears the keyboard asks one layout commit carries (`child-placement.keyboard-ask`), across
    /// all its views: for each editor, the child that carries its highest. One above every ask
    /// acted on for that editor moves the keyboard to its child at once, the compositor moving it
    /// there as the commit is applied, whether the child's app runs yet or not
    /// (decisions/keys_are_never_held.md): one event an editor per commit.
    pub(super) fn hear_keyboard_asks(&mut self, children: &[ChildPlacements]) {
        let mut asked: Vec<(EditorInstanceId, ChildId, u64)> = Vec::new();
        for placements in children {
            for placement in &placements.children {
                match asked
                    .iter_mut()
                    .find(|(editor, ..)| *editor == placements.instance)
                {
                    Some(held) if placement.keyboard_ask > held.2 => {
                        *held = (placements.instance, placement.child, placement.keyboard_ask);
                    }
                    Some(_) => {}
                    None => {
                        asked.push((placements.instance, placement.child, placement.keyboard_ask))
                    }
                }
            }
        }
        for (instance, child, ask) in asked {
            let Some(entry) = self.entries.get_mut(&instance) else {
                continue;
            };
            if ask > entry.keyboard_ask {
                entry.keyboard_ask = ask;
                entry.asked_child = Some(child);
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::KeyboardAsked(Some(child)),
                );
            }
        }
        // An ask whose child its editor no longer places is withdrawn.
        for placements in children {
            let Some(entry) = self.entries.get_mut(&placements.instance) else {
                continue;
            };
            let Some(child) = entry.asked_child else {
                continue;
            };
            let placed = entry
                .screens
                .values()
                .chain(entry.anchored.iter().map(|held| &held.screen))
                .any(|screen| {
                    screen
                        .children
                        .children
                        .iter()
                        .any(|placement| placement.child == child)
                });
            if !placed {
                entry.asked_child = None;
                super::events::emit(
                    &self.serving.app_id,
                    placements.instance,
                    InstanceEvent::KeyboardAsked(None),
                );
            }
        }
    }

    /// The host asks that `child` of `instance` take the keyboard, as a view that hands the
    /// keyboard it has to the child that fills it does: the compositor moves it there as it
    /// would for the editor's own ask.
    pub(super) fn ask_keyboard(&mut self, instance: EditorInstanceId, child: ChildId) -> bool {
        if !self.entries.contains_key(&instance) {
            return false;
        }
        super::events::emit(
            &self.serving.app_id,
            instance,
            InstanceEvent::KeyboardAsked(Some(child)),
        );
        true
    }

    pub(super) fn only_moves(&self, placements: &ChildPlacements) -> bool {
        let Some(screen) = self.any_screen(placements.instance, placements.view) else {
            return false;
        };
        let current = &screen.children.children;
        current.len() == placements.children.len()
            && current
                .iter()
                .zip(&placements.children)
                .all(|(current, next)| {
                    (
                        current.child,
                        current.mode,
                        current.own_frame,
                        current.top_bar,
                        current.layer,
                        current.intrinsic,
                    ) == (
                        next.child,
                        next.mode,
                        next.own_frame,
                        next.top_bar,
                        next.layer,
                        next.intrinsic,
                    )
                })
    }

    pub(super) fn host_children(
        &self,
        instance: EditorInstanceId,
        region: ViewId,
        rect: Rect,
        clip: Rect,
        view: Option<EditorView>,
    ) -> (Vec<HostChild>, Holes) {
        let Some((entry, screen)) = self
            .entries
            .get(&instance)
            .and_then(|entry| Some((entry, entry.screens.get(&region)?)))
        else {
            return (Vec::new(), Holes::default());
        };
        let table = &screen.children;
        let origin = rect.min.to_vec2();
        let scale = screen.shown_scale(rect);
        let laid_view = entry.views.at(screen.serial).copied();
        let mut children = Vec::new();
        let mut holes = Holes::default();
        let mut live = 0;
        let mut shown_tabs = HashSet::default();
        let layers = host_anchored(screen, &entry.anchored, region);
        let framing = self
            .framing(instance)
            .filter(|(view, ..)| *view == region)
            .map(|(_, child, _)| child);
        if let Some(report) = &screen.report {
            let painted: Vec<Rect> = report
                .painted
                .iter()
                .map(|painted| host_rect(*painted, origin, scale))
                .collect();
            if !painted.is_empty() {
                for piece in rect.intersect(clip).subtract(&painted) {
                    holes.holes.push(Hole {
                        rect: piece,
                        occluders: Vec::new(),
                    });
                }
            }
        }
        let in_layers = entry.anchored.iter().filter_map(|held| {
            let layer = layers.iter().find(|layer| layer.id == held.view)?;
            let from = layer.rect.min.to_vec2();
            let moved = layer.rect.min - held.placement.rect.min;
            Some(held.screen.children.children.iter().map(move |child| {
                let mut child = child.clone();
                child.rect = child.rect.translate(from);
                child.clip = child.clip.translate(from);
                child.anchor = child.anchor.map(|anchor| anchor.translate(moved));
                (usize::MAX, child, Some(layer))
            }))
        });
        let placed: Vec<(usize, ChildPlacement, Option<&HostAnchored>)> = table
            .children
            .iter()
            .enumerate()
            .map(|(index, child)| (index, child.clone(), None))
            .chain(in_layers.flatten())
            .collect();
        let mut keyboards = Vec::new();
        for (index, child, layer) in placed {
            let child = &child;
            if self
                .entries
                .get(&instance)
                .and_then(|entry| entry.role.block())
                .is_some_and(|block| be_host_stack::revisions::source(block.id).is_some())
                && !matches!(
                    child.content,
                    ChildContent::Block { .. } | ChildContent::WebView(_)
                )
            {
                continue;
            }
            let content = match &child.content {
                ChildContent::Block {
                    block_id,
                    block_type,
                    view_block,
                    editor,
                } => super::HostContent::Block {
                    block_id: self
                        .entries
                        .get(&instance)
                        .and_then(|entry| entry.role.block())
                        .map_or_else(
                            || Uuid::from_bytes(*block_id),
                            |parent| {
                                be_host_stack::revisions::alias(
                                    parent.id,
                                    Uuid::from_bytes(*block_id),
                                )
                            },
                        ),
                    block_type: Uuid::from_bytes(*block_type),
                    view_block: if self
                        .entries
                        .get(&instance)
                        .and_then(|entry| entry.role.block())
                        .is_some_and(|parent| be_host_stack::revisions::source(parent.id).is_some())
                    {
                        None
                    } else {
                        view_block.map(Uuid::from_bytes)
                    },
                    editor: editor.map(Uuid::from_bytes),
                },
                ChildContent::Host(panel) => super::HostContent::Panel(*panel),
                ChildContent::Window(window) => super::HostContent::Window(*window),
                ChildContent::Creation { editor, template } => super::HostContent::Creation {
                    editor: Uuid::from_bytes(*editor),
                    template: template.clone(),
                },
                ChildContent::ArtifactSettings { block_id } => {
                    super::HostContent::ArtifactSettings(Uuid::from_bytes(*block_id))
                }
                ChildContent::DockTab(path) => match super::docks::resolve(instance, path) {
                    Some((block, tab)) if shown_tabs.insert((block, tab)) => {
                        super::HostContent::DockTab { block, tab }
                    }
                    _ => continue,
                },
                ChildContent::Picker { filter, parent } => super::HostContent::Picker {
                    filter: filter.clone(),
                    parent: *parent,
                },
                ChildContent::Rename(block) => super::HostContent::Rename(Uuid::from_bytes(*block)),
                ChildContent::Export { block_id, request } => super::HostContent::Export {
                    block: Uuid::from_bytes(*block_id),
                    request: request.clone(),
                },
                ChildContent::WebView(_) => continue,
            };
            if !child.rect.is_positive() && child.mode != ChildMode::Hidden {
                continue;
            }
            let requested = match (region, child.mode) {
                (_, ChildMode::Hidden) => ChildMode::Hidden,
                (ViewId::PREVIEW, _) => ChildMode::Preview,
                (_, ChildMode::Active) if screen.revoked.contains(&child.child) => {
                    ChildMode::Passive
                }
                (_, mode) => mode,
            };
            let mode = match requested {
                ChildMode::Preview | ChildMode::Hidden => requested,
                mode => {
                    live += 1;
                    match live > MAX_LIVE_CHILDREN {
                        true => ChildMode::Preview,
                        false => mode,
                    }
                }
            };
            let anchor = child.anchor.map(|anchor| match layer {
                Some(_) => anchor,
                None => host_rect(anchor, origin, scale),
            });
            let (child_rect, view_rect, child_clip, occluders) = match layer {
                Some(layer) => {
                    let rect = child.rect;
                    let clip = child.clip.intersect(layer.rect).intersect(layer.bounds);
                    (rect, rect, clip, Vec::new())
                }
                None => {
                    let child_rect = host_rect(child.rect, origin, scale);
                    let (view_rect, child_clip) = match (child.follows_view, laid_view, view) {
                        (true, Some(laid_view), Some(view)) => (
                            host_rect(through(child.rect, laid_view, view), origin, scale),
                            host_rect(followed_clip(child, laid_view, view), origin, scale),
                        ),
                        _ => (child_rect, host_rect(child.clip, origin, scale)),
                    };
                    let occluders: Vec<Rect> = table
                        .occluders
                        .iter()
                        .filter(|occluder| occluder.after as usize > index)
                        .map(|occluder| host_rect(occluder.rect, origin, scale))
                        .collect();
                    (child_rect, view_rect, child_clip.intersect(clip), occluders)
                }
            };
            if layer.is_none()
                && matches!(
                    mode,
                    ChildMode::Active | ChildMode::Live | ChildMode::InPlace
                )
            {
                let interactive = child_rect.intersect(child_clip);
                if interactive.is_positive() {
                    holes.holes.push(Hole {
                        rect: interactive,
                        occluders: occluders.clone(),
                    });
                }
            }
            children.push(HostChild {
                child: child.child,
                frame_owner: matches!(mode, ChildMode::Active | ChildMode::Live)
                    && !screen.frame_revoked.contains(&child.child),
                own_frame: child.own_frame,
                takes_frame: layer.is_none() && framing == Some(child.child),
                top_bar: child.top_bar,
                content,
                rect: child_rect,
                view_rect,
                occluders,
                clip: child_clip,
                layer: child.layer,
                mode,
                intrinsic: child.intrinsic,
                fit: child.fit.map(|size| size * scale),
                rotation: child.rotation,
                opacity: child.opacity,
                corner_radius: match layer {
                    Some(_) => child.corner_radius,
                    None => child.corner_radius * scale.x.min(scale.y),
                },
                dialog: child.dialog,
                anchored: layer.map(|layer| layer.id),
                keyboard: layer.is_some_and(|layer| {
                    layer.keyboard && {
                        let first = !keyboards.contains(&layer.id);
                        keyboards.push(layer.id);
                        first
                    }
                }),
                sheet: layer.is_some_and(|layer| layer.edge),
                anchor,
                fullscreen: child.fullscreen,
            });
        }
        (children, holes)
    }

    pub(super) fn revoke_active(&mut self, instance: EditorInstanceId, region: ViewId) -> bool {
        let Some(screen) = self
            .entries
            .get_mut(&instance)
            .and_then(|entry| entry.screens.get_mut(&region))
        else {
            return false;
        };
        let mut revoked = false;
        for child in &screen.children.children {
            if child.mode == ChildMode::Active {
                revoked |= screen.revoked.insert(child.child);
            }
        }
        revoked
    }

    pub(super) fn content_view(&self, instance: EditorInstanceId) -> ViewId {
        self.content_view_besides(instance, None)
            .unwrap_or(ViewId::MAIN)
    }

    /// The view holding the instance's content other than `besides`: its main view, or the dock
    /// tab view its content moved to once its dock joined its placer's.
    pub(super) fn content_view_besides(
        &self,
        instance: EditorInstanceId,
        besides: Option<ViewId>,
    ) -> Option<ViewId> {
        let entry = self.entries.get(&instance)?;
        let holds = |view: &ViewId| {
            Some(*view) != besides
                && entry.screens.get(view).is_some_and(|screen| {
                    screen.mounted > 0
                        && screen
                            .report
                            .as_ref()
                            .is_some_and(|report| report.content.is_some())
                })
        };
        if holds(&ViewId::MAIN) {
            return Some(ViewId::MAIN);
        }
        entry
            .screens
            .iter()
            .filter(|(_, screen)| screen.request.placement == ViewPlacement::Dock)
            .map(|(view, _)| *view)
            .find(holds)
    }

    pub(super) fn frame_child(
        &self,
        instance: EditorInstanceId,
    ) -> Option<(ViewId, ChildId, Uuid)> {
        self.framing(instance)
    }

    /// The child that takes the frame of `instance`'s content view over, if any: the first
    /// active or live block placed without a frame of its own, not taken back and with a
    /// positive rect, in a content view with a frame. By its view, its id and its block.
    fn framing(&self, instance: EditorInstanceId) -> Option<(ViewId, ChildId, Uuid)> {
        let view = self.content_view(instance);
        let screen = self.entries.get(&instance)?.screens.get(&view)?;
        screen.request.frame?;
        screen
            .children
            .children
            .iter()
            .filter(|child| {
                matches!(child.mode, ChildMode::Active | ChildMode::Live)
                    && !child.own_frame
                    && !screen.frame_revoked.contains(&child.child)
                    && !screen.revoked.contains(&child.child)
                    && child.rect.is_positive()
            })
            .find_map(|child| {
                Some((
                    view,
                    child.child,
                    Uuid::from_bytes(child.content.block_id()?),
                ))
            })
    }

    pub(super) fn frame_children(
        &self,
    ) -> Vec<(EditorInstanceId, Option<super::docks::DockedChild>)> {
        self.entries
            .keys()
            .map(|instance| {
                let framed =
                    self.framing(*instance)
                        .map(|(view, child, block)| super::docks::DockedChild {
                            child,
                            tab: view.0,
                            block,
                        });
                (*instance, framed)
            })
            .collect()
    }

    /// Takes back the frame the children of `instance`'s view `region` took over, keeping them
    /// active: whether any had it.
    fn revoke_frame_children(&mut self, instance: EditorInstanceId, region: ViewId) -> bool {
        let Some(screen) = self.screen_mut(instance, region) else {
            return false;
        };
        let mut revoked = false;
        for child in &screen.children.children {
            if matches!(child.mode, ChildMode::Active | ChildMode::Live)
                && !child.own_frame
                && !screen.revoked.contains(&child.child)
            {
                revoked |= screen.frame_revoked.insert(child.child);
            }
        }
        revoked
    }

    pub(super) fn revoke_frame_child(&mut self, instance: EditorInstanceId) {
        let view = self.content_view(instance);
        let Some(screen) = self
            .entries
            .get_mut(&instance)
            .and_then(|entry| entry.screens.get_mut(&view))
        else {
            return;
        };
        for child in &screen.children.children {
            if matches!(child.mode, ChildMode::Active | ChildMode::Live) && !child.own_frame {
                screen.frame_revoked.insert(child.child);
            }
        }
    }

    pub(super) fn set_child_statuses(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        statuses: Vec<HostChildStatus>,
    ) -> Vec<Outbound> {
        let Some(screen) = self
            .entries
            .get_mut(&instance)
            .and_then(|entry| entry.screens.get_mut(&region))
        else {
            return Vec::new();
        };
        report_statuses(instance, region, &mut screen.reported_statuses, statuses)
    }

    /// Sets the statuses of the children an editor a root guest embeds placed in its view
    /// `region`, as the root shows them (`Forwarded::show_children`): what changed since the
    /// last, for the editor to hear.
    pub(super) fn set_forwarded_statuses(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        statuses: Vec<HostChildStatus>,
    ) -> Vec<Outbound> {
        let Some(entry) = self.entries.get_mut(&instance) else {
            return Vec::new();
        };
        let reported = entry.forwarded_statuses.entry(region).or_default();
        let told = report_statuses(instance, region, reported, statuses);
        if reported.is_empty() {
            entry.forwarded_statuses.remove(&region);
        }
        told
    }

    pub(super) fn picked(&self, instance: EditorInstanceId) -> Option<BlockPick> {
        self.entries.get(&instance)?.picked.clone()
    }

    pub(super) fn card(&self, instance: EditorInstanceId) -> bool {
        self.entries.get(&instance).is_some_and(|entry| entry.card)
    }

    pub(super) fn statuses(&self, layout: &ScreenLayout, pass: u64) -> Vec<super::InstanceStatus> {
        let mut statuses: Vec<_> = self
            .entries
            .iter()
            .map(|(instance, entry)| {
                let mut screens: Vec<_> = entry
                    .screens
                    .values()
                    .map(|screen| {
                        let metrics = &screen.request.metrics;
                        let placement = layout
                            .screens
                            .iter()
                            .find(|placement| placement.screen == screen.request.screen)
                            .map(|placement| {
                                [placement.surface, placement.width, placement.height]
                            });
                        super::ScreenStatus {
                            screen: screen.request.screen,
                            view: screen.request.view,
                            logical: metrics.logical,
                            pixels: [metrics.pixel_width, metrics.pixel_height],
                            scale_factor: metrics.scale_factor,
                            raster: metrics.raster,
                            used: screen.used,
                            placement,
                            drawn: screen.mounted > 0 || screen.last_seen >= pass,
                            children: screen.children.children.len(),
                            serial: screen.serial,
                        }
                    })
                    .collect();
                screens.sort_by_key(|screen| screen.screen.0);
                super::InstanceStatus {
                    instance: *instance,
                    block: entry.role.block().map(|block| block.id),
                    role: match entry.role {
                        InstanceRole::Editor(..) => "editor",
                        InstanceRole::Creation(..) => "creation",
                        InstanceRole::Picker(..) => "picker",
                        InstanceRole::Rename(..) => "rename",
                        InstanceRole::Export(..) => "export",
                        InstanceRole::Artifact(..) => "artifact",
                        InstanceRole::Host(..) => "host",
                    },
                    opened: entry.opened,
                    intrinsic: entry.intrinsic,
                    view: entry.view.map(|view| view.rect),
                    artifact: matches!(entry.role, InstanceRole::Artifact(..)).then(|| {
                        super::ArtifactStatus {
                            data: entry.artifact.data.len(),
                            draft: entry.artifact.draft.as_ref().map(Vec::len),
                            description: entry.artifact.description.as_ref().map(|description| {
                                match description {
                                    ArtifactDescription::Described(summary) => summary.clone(),
                                    ArtifactDescription::Unreadable(error) => {
                                        format!("unreadable: {error}")
                                    }
                                }
                            }),
                        }
                    }),
                    screens,
                }
            })
            .collect();
        statuses.sort_by_key(|status| status.instance.0);
        statuses
    }

    pub(super) fn dialog_status(&self, instance: EditorInstanceId) -> Option<DialogStatus> {
        self.entries.get(&instance).map(|entry| entry.dialog)
    }

    pub(super) fn forget_dialog_answer(&mut self, instance: EditorInstanceId) {
        if let Some(entry) = self.entries.get_mut(&instance) {
            entry.dialog.answer = None;
        }
    }

    pub(super) fn dismiss(&self, instance: EditorInstanceId) -> Vec<Outbound> {
        if !self.entries.contains_key(&instance) {
            return Vec::new();
        }
        vec![Outbound::Event(instance, EditorEvent::Dismiss)]
    }

    pub(super) fn commit_creation(&self, instance: EditorInstanceId) -> Vec<Outbound> {
        if !self.entries.contains_key(&instance) {
            return Vec::new();
        }
        vec![Outbound::Editor(instance, EditorCall::CommitCreation)]
    }

    pub(super) fn intrinsic_size(&self, instance: EditorInstanceId) -> Option<Vec2> {
        self.entries.get(&instance)?.intrinsic
    }

    pub(super) fn reported_a_frame(&self, instance: EditorInstanceId) -> bool {
        self.entries
            .get(&instance)
            .is_some_and(|entry| entry.screens.values().any(|screen| screen.report.is_some()))
    }

    pub(super) fn view_size(&self, instance: EditorInstanceId, region: ViewId) -> Option<Vec2> {
        self.entries.get(&instance)?.screens.get(&region)?.used
    }

    pub(super) fn adopt_window(&mut self, open: &WindowOpen, layout: &ScreenLayout) {
        let instance = open.opener.instance;
        let Some(placed) = layout
            .placement(open.screen)
            .filter(|placed| placed.instance == instance && placed.view == open.view)
        else {
            return;
        };
        let Some(entry) = self.entries.get_mut(&instance) else {
            return;
        };
        if entry
            .screens
            .get(&open.view)
            .is_some_and(|screen| screen.request.screen == open.screen || screen.mounted > 0)
        {
            return;
        }
        let size = open.size;
        let shown = Rect::from_min_size(beui::Pos2::ZERO, size);
        entry.screens.insert(
            open.view,
            Screen::new(
                ScreenRequest {
                    screen: open.screen,
                    instance,
                    view: open.view,
                    placement: ViewPlacement::Host(HostView::Window),
                    metrics: viewport_metrics(size, shown, placed.scale_factor(), placed.raster()),
                    frame: None,
                    windows: true,
                    host_place: None,
                    origin: None,
                    docked: false,
                    anchor_space: None,
                    fit: false,
                },
                0,
                &self.heard,
            ),
        );
    }

    pub(super) fn set_frame_reports(&mut self, reports: Vec<FrameReport>) -> bool {
        for entry in self.entries.values_mut() {
            entry.menu_picked = entry.menu_picked.and_then(|left| left.checked_sub(1));
        }
        let mut changed = false;
        for mut report in reports {
            let mut tree = report
                .description
                .as_mut()
                .and_then(|description| description.tree.take())
                .map(beui::accesskit::TreeUpdate::from);
            let actions = report.actions.take();
            for entry in self.entries.values_mut() {
                let anchored = entry
                    .anchored
                    .iter_mut()
                    .map(|held| (held.view, &mut held.screen, true));
                if let Some((view, screen, anchored)) = entry
                    .screens
                    .iter_mut()
                    .map(|(view, screen)| (*view, screen, false))
                    .chain(anchored)
                    .find(|(_, screen, _)| screen.request.screen == report.screen)
                {
                    if let Some(actions) = actions.clone() {
                        entry.actions.insert(view, actions);
                        changed = true;
                    }
                    if let Some(tree) = tree.take() {
                        screen.accessibility.update(tree);
                        changed = true;
                    }
                    if let (Some(backdrop), false) = (&report.backdrop, anchored) {
                        entry.backdrop = Some(*backdrop);
                    }
                    changed |= screen.report.as_ref() != Some(&report);
                    screen.report = Some(report.clone());
                }
            }
        }
        changed
    }

    pub(super) fn backdrop(
        &self,
        instance: EditorInstanceId,
    ) -> Option<&be_sdk_api::accessibility::Color> {
        self.entries.get(&instance)?.backdrop.as_ref()
    }

    pub(super) fn frame_report(
        &self,
        instance: EditorInstanceId,
        region: ViewId,
    ) -> Option<&FrameReport> {
        self.entries
            .get(&instance)?
            .screens
            .get(&region)?
            .report
            .as_ref()
    }

    pub(super) fn described(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
    ) -> Option<Described<'_>> {
        let focused = self.view_focused(instance, region);
        let entry = self.entries.get_mut(&instance)?;
        let actions = entry
            .actions
            .get(&region)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let screen = match entry.screens.get_mut(&region) {
            Some(screen) => screen,
            None => entry
                .anchored
                .iter_mut()
                .find(|held| held.view == region)
                .map(|held| &mut held.screen)?,
        };
        screen.report.as_ref()?.description.as_ref()?;
        Some(Described {
            screen: screen.request.screen,
            actions,
            focused,
            tree: &mut screen.accessibility,
        })
    }

    /// The actions every view of the instance last described, the view `first` names first,
    /// each with the view it came from. A window or dock view the host does not show now offers
    /// none, and its own again once the host shows it again (`offers_actions`).
    pub(super) fn instance_actions(
        &self,
        instance: EditorInstanceId,
        first: ViewId,
    ) -> Vec<(ViewId, DescribedAction)> {
        let Some(entry) = self.entries.get(&instance) else {
            return Vec::new();
        };
        let mut views: Vec<ViewId> = entry
            .actions
            .keys()
            .copied()
            .filter(|view| offers_actions(entry, *view))
            .collect();
        views.sort_by_key(|view| (*view != first, view.0));
        views
            .into_iter()
            .flat_map(|view| {
                entry.actions[&view]
                    .iter()
                    .map(move |action| (view, action.clone()))
            })
            .collect()
    }

    /// Whether the instance may open the host's palette (`shell-message.open-palette`): it is no
    /// revision preview, shows a view, and either one of its views has the keyboard or the
    /// person picked from its frame menu within its last `MENU_PICK_COMMITS` layout commits
    /// (whose "Command palette" asks for it while a menu the host draws has the focus), so an
    /// instance in the background cannot, however long ago someone used its menu.
    pub(super) fn may_open_palette(&mut self, instance: EditorInstanceId) -> bool {
        self.entries.get_mut(&instance).is_some_and(|entry| {
            let preview = entry
                .role
                .block()
                .is_some_and(|block| be_host_stack::revisions::source(block.id).is_some());
            let picked = entry.menu_picked.take().is_some();
            let shown = entry.screens.values().any(|screen| screen.mounted > 0);
            let keyboard = entry.screens.values().any(|screen| screen.input.focused());
            !preview && shown && (keyboard || picked)
        })
    }

    /// The person picked from the instance's frame menu (`editor.menu-pick`).
    pub(super) fn note_menu_pick(&mut self, instance: EditorInstanceId) {
        if let Some(entry) = self.entries.get_mut(&instance) {
            entry.menu_picked = Some(MENU_PICK_COMMITS);
        }
    }

    /// The screen that runs the view's action `id`, while the view still describes it.
    pub(super) fn action_screen(
        &self,
        instance: EditorInstanceId,
        region: ViewId,
        id: &str,
    ) -> Option<ScreenId> {
        let entry = self.entries.get(&instance)?;
        entry
            .actions
            .get(&region)?
            .iter()
            .any(|action| action.id == id)
            .then_some(())?;
        offers_actions(entry, region).then_some(())?;
        match entry.screens.get(&region) {
            Some(screen) => Some(screen.request.screen),
            None => entry
                .anchored
                .iter()
                .find(|held| held.view == region)
                .map(|held| held.screen.request.screen),
        }
    }

    pub(super) fn request_focus(&mut self, screen: ScreenId) {
        for (instance, entry) in &self.entries {
            for (view, placed) in &entry.screens {
                if placed.request.screen == screen {
                    super::events::emit(
                        &self.serving.app_id,
                        *instance,
                        InstanceEvent::FocusRequested(*view),
                    );
                }
            }
        }
    }

    pub(super) fn drive_web_views(&mut self) -> Vec<Outbound> {
        let mut messages = Vec::new();
        for (instance, entry) in &mut self.entries {
            for web_view in entry.unshown_web_views.drain(..) {
                messages.push(Outbound::Editor(
                    *instance,
                    EditorCall::WebViewEvent {
                        web_view,
                        event: WebViewEvent::Failed("be-host can't show web pages yet.".to_owned()),
                    },
                ));
            }
        }
        messages
    }

    pub(super) fn set_presence_visible(
        &mut self,
        instance: EditorInstanceId,
        visible: bool,
    ) -> Vec<Outbound> {
        let Some(entry) = self.entries.get_mut(&instance) else {
            return Vec::new();
        };
        if entry.presence_visible == Some(visible) {
            return Vec::new();
        }
        entry.presence_visible = Some(visible);
        vec![Outbound::Event(instance, EditorEvent::Presence(visible))]
    }

    /// Asks the instance to render representation `format` of its copy
    /// `serial`; an `InstanceEvent::Rendered` with the request answers.
    pub(super) fn render_clip(
        &mut self,
        instance: EditorInstanceId,
        serial: u64,
        format: String,
    ) -> (Vec<Outbound>, Option<u64>) {
        let Some(entry) = self.entries.get_mut(&instance) else {
            return (Vec::new(), None);
        };
        entry.next_render += 1;
        let request_id = entry.next_render;
        entry.renders.insert(request_id);
        (
            vec![Outbound::Editor(
                instance,
                EditorCall::RenderClip {
                    request_id,
                    serial,
                    format,
                },
            )],
            Some(request_id),
        )
    }

    pub(super) fn grabbing(&self) -> bool {
        self.entries
            .values()
            .flat_map(|entry| entry.screens.values())
            .any(|screen| screen.window.pointer_locked)
    }

    pub(super) fn ime(
        &self,
        instance: EditorInstanceId,
        region: ViewId,
        rect: Rect,
    ) -> Option<ImeArea> {
        let screen = self.entries.get(&instance)?.screens.get(&region)?;
        let area = screen.window.ime.as_ref()?;
        let origin = rect.min.to_vec2();
        let scale = screen.shown_scale(rect);
        Some(ImeArea {
            rect: host_rect(area.rect, origin, scale),
            cursor: host_rect(area.cursor, origin, scale),
            text: area.text.clone(),
            keyboard: area.keyboard,
        })
    }

    pub(super) fn window(
        &self,
        instance: EditorInstanceId,
        region: ViewId,
    ) -> Option<&WindowRequests> {
        let screen = self.entries.get(&instance)?.screens.get(&region)?;
        Some(&screen.window)
    }

    pub(super) fn cursor(
        &self,
        instance: EditorInstanceId,
        region: ViewId,
    ) -> Option<beui::CursorIcon> {
        let screen = self.entries.get(&instance)?.screens.get(&region)?;
        Some(screen.window.cursor)
    }

    /// Tells the app its screens: the `Screens` call, then `Input::Focus` for each newly
    /// announced screen that has the keyboard, since the app's views start without it. Input
    /// sent before a screen was announced is dropped (`gate`), so the keyboard is state the
    /// screen learns here rather than input it missed.
    pub(super) fn announce(&mut self, screens: Vec<ScreenRequest>) -> Vec<Outbound> {
        let before = std::mem::replace(
            &mut self.announced,
            screens.iter().map(|screen| screen.screen).collect(),
        );
        let mut messages = Vec::new();
        for screen in self
            .entries
            .values_mut()
            .flat_map(|entry| entry.screens.values_mut())
        {
            let id = screen.request.screen;
            if self.announced.contains(&id) && !before.contains(&id) {
                // Presses made before the screen was announced were dropped (`gate`), so the app
                // never saw a Down for them: it must not see an Up without one.
                screen.input.forget_presses();
            }
            if self.announced.contains(&id) && !before.contains(&id) && screen.input.focused() {
                let mut batch = be_sdk_api::InputBatch::new(id, false);
                batch.push(be_sdk_api::TimedInput::from(be_sdk_api::Input::Focus(true)));
                // The keyboard's modifiers are state too, told with it.
                self.heard.forget();
                if let Some(modifiers) = screen.input.modifiers_now() {
                    batch.push(be_sdk_api::TimedInput::from(modifiers));
                }
                messages.push(Outbound::App(AppCall::Input(batch)));
            }
        }
        let mut sent = vec![AppCall::Screens(screens).into()];
        sent.extend(messages);
        sent
    }

    fn instance_of_screen(&self, id: ScreenId) -> Option<EditorInstanceId> {
        self.entries.iter().find_map(|(instance, entry)| {
            entry
                .screens
                .values()
                .any(|screen| screen.request.screen == id)
                .then_some(*instance)
        })
    }

    /// Translates the blocks a paste into a screen names into the ids of the
    /// instance that owns the screen, as `translate` does for messages that
    /// name their instance.
    pub(super) fn translate_pastes(&self, message: &mut Outbound) {
        let Outbound::App(AppCall::Input(batch)) = message else {
            return;
        };
        let pastes = batch
            .events
            .iter_mut()
            .filter_map(|timed| match &mut timed.input {
                beui::Input::Paste(item) | beui::Input::PastePiece(item)
                    if !item.refs.is_empty() =>
                {
                    Some(item)
                }
                _ => None,
            });
        let mut pastes = pastes.peekable();
        if pastes.peek().is_none() {
            return;
        }
        let Some(instance) = self.instance_of_screen(batch.screen) else {
            return;
        };
        let mut pasted = super::calls::Pasted {
            instance,
            items: pastes.collect(),
        };
        self.translate(&mut pasted, false);
    }

    pub(super) fn place(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
        placement: Placement,
    ) {
        if let Some(screen) = self
            .entries
            .get_mut(&instance)
            .and_then(|entry| entry.screens.get_mut(&region))
        {
            screen.placement = Some(placement);
        }
    }

    fn touch(&mut self, changes: &be_host_stack::Changes) {
        for entry in self.serving.blocks.values_mut() {
            entry.blocks_due |= changes.graph;
            entry.searches_due |= changes.search;
            if changes.every_block {
                // The stack started anew, and its version statuses count from the start again.
                entry.version_sent = None;
            }
            if !entry.stale
                && (changes.every_block || changes.blocks.iter().any(|block| entry.follows(*block)))
            {
                entry.stale = true;
            }
        }
    }

    pub(super) fn pending(&mut self) -> Vec<Outbound> {
        self.deliver();
        std::mem::take(&mut self.mailed)
    }

    /// Hands each letter to what hears it: `Instances` its own, `Serving` the serving code's.
    fn deliver(&mut self) {
        let desk = self.mail.desk;
        desk.deliver(self);
        let desk = self.serving.mail.desk;
        desk.deliver(&mut self.serving);
    }

    fn audio_changed(&mut self, instance: EditorInstanceId) {
        if let Some(player) = self
            .entries
            .get(&instance)
            .and_then(|entry| entry.audio.as_ref())
        {
            self.mailed.retain(|mailed| {
                !matches!(mailed, Outbound::Editor(to, EditorCall::AudioStatus(_)) if *to == instance)
            });
            self.mailed.push(Outbound::Editor(
                instance,
                EditorCall::AudioStatus(player.status()),
            ));
        }
    }

    pub(super) fn watch_published(
        &mut self,
        instance: EditorInstanceId,
        open: be_sdk_api::ops::MethodId,
    ) -> bool {
        let Some(entry) = self.entries.get_mut(&instance) else {
            return false;
        };
        be_host_base::watches::opened(open);
        entry.published.watch(open, self.published.get(&open));
        true
    }

    pub(super) fn unwatch_published(
        &mut self,
        instance: EditorInstanceId,
        open: be_sdk_api::ops::MethodId,
    ) {
        if let Some(entry) = self.entries.get_mut(&instance) {
            entry.published.unwatch(open);
        }
    }

    pub(super) fn published_call(
        &mut self,
        instance: EditorInstanceId,
        started: be_sdk_api::ops::Started,
    ) -> bool {
        let op = started.op;
        let shell = self.outside.shell == Some(instance);
        let queued = self.entries.get_mut(&instance).is_some_and(|entry| {
            let preview = entry
                .role
                .block()
                .is_some_and(|block| be_host_stack::revisions::source(block.id).is_some());
            !preview && entry.published.call(started, shell)
        });
        let outcome = match queued {
            true => Outcome::returned(&()),
            false => Outcome::Err(OpError::Denied),
        };
        self.serving.services.answers.push((op, outcome));
        queued
    }

    pub(super) fn shell_call(&mut self, call: ShellCall) -> bool {
        let Some(instance) = calls::instance_of(&call) else {
            self.serving
                .services
                .answers
                .push(call.refuse(OpError::Unsupported));
            return false;
        };
        let Some(entry) = self.entries.get_mut(&instance) else {
            self.serving
                .services
                .answers
                .push(call.refuse(OpError::Canceled));
            return false;
        };
        match call {
            ShellCall::Tell {
                reply, messages, ..
            } => {
                let preview = entry
                    .role
                    .block()
                    .is_some_and(|block| be_host_stack::revisions::source(block.id).is_some());
                let host = matches!(entry.role, InstanceRole::Host(..));
                self.serving.services.answers.push(reply.answer(&()));
                let mut changed = false;
                for message in messages {
                    if preview && !preview_may_tell(&message) {
                        continue;
                    }
                    // A host component has no frame or view, and no person before it: what it
                    // tells the shell of either is dropped, all but a failure it reports.
                    if host && !matches!(message, ShellMessage::ReportFailure(_)) {
                        continue;
                    }
                    changed |= self.shell_message(instance, message);
                }
                changed
            }
            ShellCall::WebViewNew { .. } if matches!(entry.role, InstanceRole::Host(..)) => {
                self.serving
                    .services
                    .answers
                    .push(call.refuse(OpError::Unsupported));
                false
            }
            ShellCall::WebViewNew { id, .. } => {
                entry.unshown_web_views.push(id);
                true
            }
            call => {
                self.serving
                    .services
                    .answers
                    .push(call.refuse(OpError::Unsupported));
                false
            }
        }
    }

    /// Takes what a root relays of what its dialog `instance` told the shell
    /// (`Forwarded::shell_told`): the block it picked, its answer, whether it takes Escape itself
    /// and whether it shows as a card, which its placer's status says, and the settings an
    /// artifact's settings view edited, which its host applies once committed. Anything else is
    /// the root's to act on, and is dropped.
    pub(super) fn hear_relayed_shell(
        &mut self,
        instance: EditorInstanceId,
        messages: Vec<ShellMessage>,
    ) {
        for message in messages {
            if matches!(
                message,
                ShellMessage::Picked(_)
                    | ShellMessage::CloseDialog(_)
                    | ShellMessage::HandlesDismiss(_)
                    | ShellMessage::ShowCard(_)
                    | ShellMessage::ArtifactEdited(_)
            ) {
                self.shell_message(instance, message);
            }
        }
    }

    /// Takes what one `tell` carried; whether it changed what the host shows.
    fn shell_message(&mut self, instance: EditorInstanceId, message: ShellMessage) -> bool {
        let Some(entry) = self.entries.get_mut(&instance) else {
            return false;
        };
        match message {
            ShellMessage::Details => {
                if !super::docks::details(instance) {
                    super::events::emit(&self.serving.app_id, instance, InstanceEvent::Details);
                }
            }
            ShellMessage::Menu(MenuSet { view, items }) => match MenuEntry::nest(items.clone()) {
                Ok(menu) => {
                    match menu.is_empty() {
                        true => entry.menus.remove(&view),
                        false => entry.menus.insert(view, menu),
                    };
                    super::docks::set_menu(instance, view, items);
                }
                Err(_) => return false,
            },
            ShellMessage::ChildMenuPick(ChildMenuChoice { child, id, anchor }) => {
                let anchored = entry.anchored.iter().map(|held| &held.screen);
                let block = entry
                    .screens
                    .values()
                    .chain(anchored)
                    .flat_map(|screen| &screen.children.children)
                    .find(|placed| placed.child == child)
                    .and_then(|placed| shown_block(&placed.content));
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::ChildMenuPick {
                        child,
                        block,
                        id,
                        anchor,
                    },
                );
            }
            ShellMessage::Copy(ClipOffer { serial, items }) => {
                host::copy(host::CopiedClip {
                    app_id: self.serving.app_id.clone(),
                    instance,
                    serial,
                    items,
                });
                return false;
            }
            ShellMessage::Paste => {
                host::request_paste();
                return false;
            }
            ShellMessage::DragBlock(DragStart {
                block_id,
                block_type,
            }) => {
                let drag = BlockDrag {
                    block_id: Uuid::from_bytes(block_id),
                    block_type: Uuid::from_bytes(block_type),
                };
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::BlockDrag(drag),
                );
            }
            ShellMessage::DragAccepted(accepted) => {
                let changed = entry.drag_accepted != accepted;
                entry.drag_accepted = accepted;
                return changed;
            }
            ShellMessage::IntrinsicSize(size) => {
                if entry.screens.values().any(|screen| screen.request.fit) {
                    return false;
                }
                let intrinsic = size;
                let changed = entry.intrinsic != intrinsic;
                entry.intrinsic = intrinsic;
                return changed;
            }
            ShellMessage::LeaveFrame => {
                super::events::emit(&self.serving.app_id, instance, InstanceEvent::Leaving);
            }
            ShellMessage::ReportFailure(message) => {
                be_host_base::notices::report(message);
                return false;
            }
            ShellMessage::ViewStopped(ViewEnd { view, stopped }) => {
                let Some(screen) = entry.screens.get_mut(&view) else {
                    return false;
                };
                screen.stopped = Some(stopped);
            }
            ShellMessage::Present(presenting) => return self.set_presenting(instance, presenting),
            ShellMessage::ChangeView(change) => {
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::ViewChange(change),
                );
            }
            ShellMessage::Focused(focus) => {
                let focus = Focus {
                    block: focus.block_id.map(|block_id| {
                        (
                            Uuid::from_bytes(block_id),
                            Uuid::from_bytes(focus.block_type),
                        )
                    }),
                    editor: focus.editor.map(Uuid::from_bytes),
                    via: focus.via.into_iter().map(Uuid::from_bytes).collect(),
                };
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::Focused(focus),
                );
            }
            ShellMessage::HandlesDismiss(handles) => {
                let changed = entry.dialog.handles_dismiss != handles;
                entry.dialog.handles_dismiss = handles;
                return changed;
            }
            ShellMessage::CloseDialog(answer) => {
                if entry.dialog.answer.is_some() {
                    return false;
                }
                entry.dialog.answer = Some(answer);
            }
            ShellMessage::DismissChild(child) => {
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::ChildDismissed(child),
                );
            }
            ShellMessage::CloseChild(child) => {
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::ChildClosed(child),
                );
            }
            // The runtime opens the palette before it hands the call here.
            ShellMessage::OpenPalette(_) => {}
            ShellMessage::ShowCard(card) => {
                if entry.card == card {
                    return false;
                }
                entry.card = card;
            }
            ShellMessage::Picked(pick) => {
                if entry.picked.is_some() {
                    return false;
                }
                entry.picked = Some(pick);
            }
            ShellMessage::CommitChild(ChildCreation {
                child,
                parent,
                name,
            }) => {
                let commit = ChildCommit {
                    child,
                    parent,
                    name,
                };
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::ChildCommitted(commit),
                );
            }
            ShellMessage::ArtifactDescribed(description) => {
                entry.artifact.description = Some(description);
            }
            ShellMessage::ArtifactFailed(failure) => {
                entry.artifact.failure = failure;
            }
            ShellMessage::ArtifactEdited(data) => {
                let changed = entry.artifact.draft.as_ref() != Some(&data);
                entry.artifact.draft = Some(data);
                return changed;
            }
            ShellMessage::PlayAudio(command) => {
                let changes = self.mail.audio_changes.1.clone();
                let player = entry.audio.get_or_insert_with(|| {
                    super::audio::open(Box::new(move || changes.send(instance)))
                });
                match command {
                    AudioCommand::Load(source) => player.load(source),
                    AudioCommand::Toggle => player.toggle(),
                    AudioCommand::Reset => player.reset(),
                }
            }
        }
        true
    }

    pub(super) fn answered(&mut self, instance: EditorInstanceId, answer: EditorAnswer) -> bool {
        let Some(entry) = self.entries.get_mut(&instance) else {
            return false;
        };
        match answer {
            EditorAnswer::Created(created) => {
                let created = created
                    .map(Uuid::from_bytes)
                    .map_err(|failure| failure.to_string());
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::Created(created),
                );
            }
            EditorAnswer::Regenerated(outcome) => {
                let outcome = outcome.map_err(|failure| failure.to_string());
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::ArtifactOutcome(outcome),
                );
            }
            EditorAnswer::Rendered { request_id, body } => {
                if entry.renders.remove(&request_id) {
                    super::events::emit(
                        &self.serving.app_id,
                        instance,
                        InstanceEvent::Rendered {
                            request: request_id,
                            body,
                        },
                    );
                }
            }
        }
        true
    }

    pub(super) fn debug_call(&mut self, instance: EditorInstanceId, call: DebugCall) -> bool {
        match call {
            DebugCall::Performance {
                reply,
                group,
                measurements,
            } => {
                self.serving.services.answers.push(reply.answer(&()));
                for measurement in measurements {
                    match measurement {
                        PerformanceMeasurement::Duration { name, nanoseconds } => {
                            performance::record_group_duration(
                                &group,
                                &name,
                                std::time::Duration::from_nanos(nanoseconds),
                            );
                        }
                        PerformanceMeasurement::Count { name, count } => {
                            performance::record_group_count(&group, &name, count);
                        }
                    }
                }
                false
            }
            DebugCall::SimulateAccess {
                reply,
                block,
                access,
            } => {
                let Some(_) = self.entries.get(&instance) else {
                    self.serving
                        .services
                        .answers
                        .push((reply.into_op(), Outcome::Err(OpError::Canceled)));
                    return false;
                };
                self.serving.services.answers.push(reply.answer(&()));
                let id = Uuid::from_bytes(block);
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::Action(EditorAction::SimulateAccess { id, access }),
                );
                true
            }
            call @ (DebugCall::DebugTemplatesWatchNew { .. }
            | DebugCall::DebugTemplatesWatchNext { .. }) => {
                self.serving
                    .services
                    .answers
                    .push(call.refuse(OpError::Unsupported));
                false
            }
        }
    }

    pub(super) fn show_dialog(
        &self,
        instance: EditorInstanceId,
        block: Uuid,
        dialog: be_sdk_api::ShellDialog,
    ) -> Vec<Outbound> {
        if !self.entries.contains_key(&instance) {
            return Vec::new();
        }
        let block = self.serving.local(instance, block.into_bytes());
        vec![Outbound::Event(
            instance,
            EditorEvent::ShowDialog(DialogRequest { block, dialog }),
        )]
    }

    /// Tells the instance where in its block it was opened (`editor-event.reveal`).
    pub(super) fn reveal(
        &self,
        instance: EditorInstanceId,
        at: be_sdk_api::SearchLocation,
    ) -> Vec<Outbound> {
        match self.entries.contains_key(&instance) {
            true => vec![Outbound::Event(instance, EditorEvent::Reveal(at))],
            false => Vec::new(),
        }
    }

    pub(super) fn publish(&mut self, open: be_sdk_api::ops::MethodId, value: Arc<Vec<u8>>) -> bool {
        self.published.insert(open, value);
        self.watches_published(open)
    }

    pub(super) fn watches_published(&self, open: be_sdk_api::ops::MethodId) -> bool {
        self.entries.iter().any(|(instance, entry)| {
            entry
                .published
                .watches(open, self.outside.shell == Some(*instance))
        })
    }

    pub(super) fn take_calls(&mut self, accept: &mut dyn FnMut(&be_sdk_api::ops::Started) -> bool) {
        let mut instances: Vec<_> = self.entries.keys().copied().collect();
        instances.sort_by_key(|instance| instance.0);
        for instance in instances {
            if let Some(entry) = self.entries.get_mut(&instance) {
                entry.published.take_calls(accept);
            }
        }
    }

    pub(super) fn set_shell(&mut self, shell: Option<EditorInstanceId>) -> bool {
        if self.outside.shell == shell {
            return false;
        }
        self.outside.shell = shell;
        self.outside.phone_layout = false;
        true
    }

    /// Whether the shell said it lays out as on a phone.
    pub(super) fn phone_layout(&self) -> bool {
        self.outside.phone_layout
    }

    pub(super) fn set_focus(&mut self, focus: Focus) -> bool {
        if self.focus == focus {
            return false;
        }
        self.focus = focus;
        true
    }
}

fn through(rect: Rect, laid_view: EditorView, view: EditorView) -> Rect {
    if (laid_view.rect.min, laid_view.scale) == (view.rect.min, view.scale) {
        return rect;
    }
    let scale = ratio(view.scale, laid_view.scale);
    Rect::from_min_size(
        view.rect.min + (rect.min - laid_view.rect.min) * scale,
        rect.size() * scale,
    )
}

/// The statuses of the children an instance placed in its view `region` that changed since
/// those `reported`, which it keeps for the next time: the message that tells the editor, if
/// any did. A child left out of `statuses` is no longer reported.
fn report_statuses(
    instance: EditorInstanceId,
    region: ViewId,
    reported: &mut HashMap<ChildId, ChildStatus>,
    statuses: Vec<HostChildStatus>,
) -> Vec<Outbound> {
    let mut changed = Vec::new();
    let live: HashSet<ChildId> = statuses.iter().map(|status| status.child).collect();
    for status in statuses {
        let status = ChildStatus {
            instance,
            view: region,
            child: status.child,
            available: status.available,
            intrinsic: status.intrinsic.map(|size| Vec2 {
                x: size.x,
                y: size.y,
            }),
            active: status.active,
            interaction: status.interaction,
            capabilities: status.capabilities,
            resize: status.resize,
            error: status.error,
            menu: MenuEntry::flatten(&status.menu),
            creation: status.creation,
            preview: status.preview,
            dialog: status.dialog,
            picked: status.picked.clone(),
            card: status.card,
            title: status.title,
            icon: status.icon,
            group: status.group,
            raised: status.raised,
            rung: status.rung,
            minimized: status.minimized,
            fullscreen: status.fullscreen,
            notice: status.notice,
            menu_asked: status.menu_asked,
        };
        if reported.get(&status.child) == Some(&status) {
            continue;
        }
        reported.insert(status.child, status.clone());
        changed.push(status);
    }
    reported.retain(|child, _| live.contains(child));
    match changed.is_empty() {
        true => Vec::new(),
        false => vec![Outbound::Editor(
            instance,
            EditorCall::ChildStatuses(changed),
        )],
    }
}

fn followed_clip(child: &ChildPlacement, laid_view: EditorView, view: EditorView) -> Rect {
    let clip = child.clip;
    let swept = beui::Rotation::new(child.rect.center(), child.rotation).bounds(child.rect);
    let held = |clipped: f32, own: f32, open: f32| match (clipped - own).abs() > 0.01 {
        true => clipped,
        false => open,
    };
    let held = Rect::from_min_max(
        pos2(
            held(clip.min.x, swept.min.x, f32::MIN),
            held(clip.min.y, swept.min.y, f32::MIN),
        ),
        pos2(
            held(clip.max.x, swept.max.x, f32::MAX),
            held(clip.max.y, swept.max.y, f32::MAX),
        ),
    );
    through(swept, laid_view, view).intersect(held)
}

fn host_rect(rect: Rect, origin: Vec2, scale: Vec2) -> Rect {
    Rect::from_min_size(
        pos2(rect.min.x * scale.x, rect.min.y * scale.y) + origin,
        vec2(rect.width() * scale.x, rect.height() * scale.y),
    )
}

fn ratio(current: f32, published: f32) -> f32 {
    match published > 0.0 && current > 0.0 {
        true => current / published,
        false => 1.0,
    }
}

fn allowed(url: &str, hosts: &[String]) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    hosts
        .iter()
        .any(|allowed| allowed == be_sdk_manifest::ANY_HOST || allowed == host)
}

fn only_moved(sent: Option<AnchorSpace>, now: Option<AnchorSpace>) -> bool {
    match (sent, now) {
        (Some(sent), Some(now)) => {
            sent.bounds == now.bounds && sent.to_host.scale == now.to_host.scale
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;

fn entry_menu_holds(instances: &Instances, instance: EditorInstanceId) -> Option<ViewId> {
    let view = instances.content_view(instance);
    instances
        .entries
        .get(&instance)?
        .menus
        .contains_key(&view)
        .then_some(view)
}

/// The origin of the web page the host runs in, empty natively (`OpenBlock::page_origin`).
fn page_origin() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let global = js_sys::global();
        js_sys::Reflect::get(&global, &"location".into())
            .and_then(|location| js_sys::Reflect::get(&location, &"origin".into()))
            .ok()
            .and_then(|origin| origin.as_string())
            .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        String::new()
    }
}

/// Whether the view's actions stand in the host's palette: the main view's always (an instance
/// whose content a dock view shows may never mount it), any other view's while the host shows
/// it, an anchored view's while it is open.
fn offers_actions(entry: &Instance, view: ViewId) -> bool {
    view.is_main()
        || entry
            .screens
            .get(&view)
            .is_some_and(|screen| screen.mounted > 0)
        || entry.anchored.iter().any(|held| held.view == view)
}

/// What the app's views described, which a restart forgets (`Run::restart`).
impl Descriptions for Instances {
    fn grafts(&mut self, each: &mut dyn FnMut(&mut Graft)) {
        for entry in self.entries.values_mut() {
            let anchored = entry.anchored.iter_mut().map(|held| &mut held.screen);
            for screen in entry.screens.values_mut().chain(anchored) {
                each(&mut screen.accessibility);
            }
        }
    }

    fn forget_actions(&mut self) {
        for entry in self.entries.values_mut() {
            entry.actions.clear();
        }
    }
}

fn shown_block(content: &ChildContent) -> Option<Uuid> {
    match content {
        ChildContent::Block { block_id, .. } => Some(Uuid::from_bytes(*block_id)),
        _ => None,
    }
}

/// What a revision preview may tell the shell: only what it draws.
fn preview_may_tell(message: &ShellMessage) -> bool {
    matches!(
        message,
        ShellMessage::Menu(_)
            | ShellMessage::Focused(_)
            | ShellMessage::ChangeView(_)
            | ShellMessage::ViewStopped(_)
            | ShellMessage::Copy(_)
            | ShellMessage::ReportFailure(_)
    )
}

fn head_value(head: super::heads::Head) -> BlockValue {
    BlockValue::Head(head.map_err(be_sdk_api::Failure::Failed))
}
