//! What the host serves an app's editors of their blocks, apart from drawing them
//! (`Serving`): their block calls, graph queries, replicas, host services and network, for
//! be-host-runtime's apps and those a root embeds. It reaches what stays with the host that runs
//! it through `ServingHost`.

use be_host_base::host;
use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api::EditorInstanceId;
use be_sdk_api::blocks::BlockValue;
use be_sdk_app_host::blocks::Subject;
use be_sdk_app_host::calls::Outbound;
use be_sdk_type_guest::editor::{FromEditor, Gesture, ToEditor};
use uuid::Uuid;

use crate::heads::{HeadRead, Heads};
use crate::members::{Members, NamesRead};
use be_host_grants::published::Published;

/// Counts every instance that came or went, in any app: what the host looks at to know the
/// blocks editors show may have changed (`roles_revision`).
static ROLES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many instances ever came or went.
pub fn roles_revision() -> u64 {
    ROLES.load(std::sync::atomic::Ordering::Acquire)
}

fn roles_changed() {
    ROLES.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
}

mod blocks;
mod children;
mod instance;
mod lifecycle;
mod network;
mod pass;
mod services;
mod shell;
mod state;
mod telling;

pub use blocks::Translate;
pub use children::{HostChildStatus, report_statuses};
pub use instance::MENU_PICK_COMMITS;
pub use pass::{ScreenTelling, Screens};
pub use state::{ArtifactState, EditorView, Focus, InstanceState};
pub use telling::Telling;

/// The block types an app is told of, with the debug templates.
#[derive(Clone, Debug, Default)]
pub struct AppCatalog {
    pub catalog: be_sdk_api::Catalog,
    pub debug_templates: Vec<be_sdk_api::DebugTemplate>,
}

#[derive(Clone, Copy)]
pub struct EditorBlock {
    pub id: Uuid,
    pub block_type: Uuid,
    pub view_block: Option<Uuid>,
}

#[derive(Clone)]
pub enum InstanceRole {
    Editor(Uuid, EditorBlock),
    Creation(Uuid, std::sync::Arc<str>),
    Artifact(Uuid, EditorBlock, Uuid),
    Picker(Uuid),
    Rename(Uuid, Uuid, bool),
    /// The Export dialog of a block (`ask_export` says what it runs), in the app of the
    /// block's editor.
    Export(Uuid, EditorBlock),
    /// A host component (the manifest's `hosts`) on a block: no frame, no view, no input
    /// (projects/be3/guides/apps/host_services.md, "Host components").
    Host(Uuid, EditorBlock),
}

impl InstanceRole {
    pub fn block(&self) -> Option<EditorBlock> {
        match self {
            Self::Editor(_, block) | Self::Artifact(_, block, _) | Self::Host(_, block) => {
                Some(*block)
            }
            Self::Creation(..) | Self::Picker(..) | Self::Rename(..) | Self::Export(..) => None,
        }
    }
}

/// What the host serves an app's editors of their blocks, apart from their screens.
#[derive(Default)]
pub struct Serving {
    /// What it serves each instance of its blocks, with the instance's role: kept beside what
    /// the host keeps of each instance's screens, an instance taken in adds its entry and one
    /// closed removes it.
    pub blocks: HashMap<EditorInstanceId, InstanceBlocks>,
    /// The mail the serving code hears (`ServingMail`).
    pub mail: ServingMail,
    /// Where the person's focus is, which each instance hears when it changes.
    focus: Focus,
    /// The device its instances open for (`Serving::connect`).
    client: Option<Uuid>,
    /// The app's block types, which it hears once, and again with the programs' editors.
    block_types: Option<std::sync::Arc<AppCatalog>>,
    /// The programs' editors, due to the app with its block types when they change.
    program_editors: be_host_base::program_editors::Hearing,
    /// What the host stack changed since the last pass.
    stack_changes: be_host_stack::ChangeWatch,
    /// The messages for each instance not taken in yet, held until it is.
    waiting: HashMap<EditorInstanceId, Vec<Outbound>>,
    /// The instances that closed, which nothing waits for.
    gone: HashSet<EditorInstanceId>,
    /// The shell among its instances, which alone hears some interfaces.
    shell: Option<EditorInstanceId>,
    /// Whether the shell said it lays out as on a phone (`set-phone-layout`), as a root's host
    /// hears it of the root's shell (`Forwarded::phone_layout`).
    phone_layout: bool,
    /// What the host publishes its editors (`Published`).
    published: Published,
    pub network: Vec<String>,
    /// Whether the app's manifest sets `block_agents`.
    pub block_agents: bool,
    /// Whether the app's manifest sets `sharing`.
    pub sharing: bool,
    pub app_id: String,
    pub services: services::Services,
    fetches: network::Fetches,
    pub epoch: u64,
    pub owners: HashMap<be_sdk_api::ops::OpId, EditorInstanceId>,
    pub early_shows: HashMap<EditorInstanceId, Vec<be_sdk_api::blocks::ShowRequest>>,
    pub accepted: Vec<be_sdk_api::ops::OpId>,
    pub relaying: HashSet<EditorInstanceId>,
}

/// What the host serves an editor of its blocks, apart from its screens.
pub struct InstanceBlocks {
    pub role: InstanceRole,
    /// What the host keeps of it apart from its screens and its blocks (`InstanceState`).
    pub state: InstanceState,
    /// Blocks it made in this run, the only ones an app whose manifest does not set `sharing`
    /// may open to anyone inside (`services::refuses_sharing`).
    made: HashSet<Uuid>,
    /// An editor opened as a Join member of its block (`opening-kind.join`), given no content,
    /// only the block's host channel: one whose access crosses between Join and View is closed
    /// at the app and opened again as the other kind.
    pub joined: bool,
    pub heads: Heads,
    members: Members,
    revision_previews: HashMap<be_sdk_api::ops::OpId, services::RevisionPreview>,
    /// The revisions last sent it of each block it listed (`services::ListedRevisions`).
    listed_revisions: services::ListedRevisions,
    pub content: Option<ContentLink>,
    pub watched: HashMap<Uuid, ContentLink>,
    pub shown: be_lib_stable_hash::HashSet<(Uuid, Uuid)>,
    /// Its block watches and replicas, which the library's dispatcher keeps
    /// (`be_sdk_app_host::blocks`).
    pub held: be_sdk_app_host::blocks::EditorBlocks,
    pub shows: Vec<be_sdk_api::blocks::ShowRequest>,
    /// Whether the answers to its block queries may have changed since they were offered.
    blocks_due: bool,
    /// What each search watch asks (`Subject::Search`).
    searches: std::collections::BTreeMap<be_sdk_api::ops::OpId, be_host_stack::SearchAsk>,
    /// Whether the answers to its searches may have changed since they were offered.
    searches_due: bool,
    version_sent: Option<u64>,
    pub stale: bool,
}

/// The mail the serving code hears: what the server and the host's services answered.
pub struct ServingMail {
    pub desk: host::Desk<Serving>,
    pub head_reads: (host::Mailbox, host::Post<HeadRead>),
    pub names_reads: (host::Mailbox, host::Post<NamesRead>),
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

/// Something an instance did that the host acts on (`ServingHost::emit`).
pub enum ServedEvent {
    /// It asked the host to open a block.
    OpenBlock(be_sdk_api::blocks::OpenRequest),
    /// It asked the host to run a command on a block.
    Command {
        block: Uuid,
        command: be_sdk_api::BlockCommand,
    },
    /// The artifact blocks it watches now.
    ArtifactWatch(Vec<Uuid>),
    /// It asked to show the details of what it shows.
    Details,
    /// It set a view's frame menu.
    Menu {
        view: be_sdk_api::ViewId,
        items: Vec<be_sdk_api::MenuItem>,
    },
    /// It asked to leave the frame it is shown in.
    Leaving,
    /// It asked the host to move its view.
    ViewChange(be_sdk_api::ViewChange),
    /// Where its focus is now.
    Focused(Focus),
    /// The person asked to dismiss a child it shows as a dialog.
    ChildDismissed(be_sdk_api::ChildId),
    /// The person asked to close a child it placed.
    ChildClosed(be_sdk_api::ChildId),
    /// It made a block of a child it placed.
    ChildCommitted(be_sdk_api::shell_types::ChildCreation),
    /// It started dragging a block out of itself.
    BlockDrag { block_id: Uuid, block_type: Uuid },
    /// The block its creation dialog made, or why it could not.
    Created(Result<Uuid, String>),
    /// How regenerating its artifact went.
    ArtifactOutcome(Result<(), String>),
    /// It closed.
    Closed,
    /// Its run at the app ended, and an ask it made for the keyboard stands no more.
    KeyboardWithdrawn,
    /// It answered a render of a copied representation asked of it (`Serving::render_clip`).
    Rendered {
        request: u64,
        body: Option<be_sdk_api::clipboard::ClipBody>,
    },
}

/// Saves a file the person names (`ServingHost::file_saver`), and hands on how that went.
pub type FileSaver =
    Box<dyn FnOnce(be_sdk_api::SavedFile, Box<dyn FnOnce(be_sdk_api::FileSave) + Send>) + Send>;

/// What the serving code (`Serving`) reaches of the host that runs it, apart from the block
/// stack: what the host that runs it keeps (be-host-runtime's `Outside`).
pub trait ServingHost {
    /// Something `instance` did that the host acts on.
    fn emit(&self, app_id: &str, instance: EditorInstanceId, event: ServedEvent);
    /// It offered what it copied (`shell-message.copy`).
    fn copy(
        &self,
        app_id: &str,
        instance: EditorInstanceId,
        clip: be_sdk_api::shell_types::ClipOffer,
    );
    /// Its editor `instance` asked for what the person pastes.
    fn paste(&self, app_id: &str, instance: EditorInstanceId);
    /// It reported a failure for the person to see.
    fn report_failure(&self, message: String);
    /// Asks the person to pick a file, for the editor `instance`.
    fn pick_file(
        &self,
        instance: EditorInstanceId,
        filter: be_sdk_api::FileFilter,
        deliver: Box<dyn FnOnce(be_sdk_api::StoredPick)>,
    );
    /// A saver for the editor `instance` that can be called later, from any thread (an export
    /// saves once it finishes).
    fn file_saver(&self, instance: EditorInstanceId) -> FileSaver;
    /// Opens a link in the person's browser, for the editor `instance`.
    fn open_link(&self, instance: EditorInstanceId, url: &str) -> Result<(), String>;
    /// Turns this device's notifications on or off for the editor `instance` (`be3:account`'s
    /// push switch), which only the platform does: answered once done, or why not.
    fn set_push_device(
        &self,
        instance: EditorInstanceId,
        on: bool,
        deliver: Box<dyn FnOnce(Result<(), String>)>,
    );
    /// Reads the staged data of `app_id`, the editor `instance`'s app (be-host-stack's
    /// `discovery::read_data`): its listing for no `path`, else the file `path` among its files,
    /// or why not.
    fn read_data(
        &self,
        app_id: &str,
        instance: EditorInstanceId,
        path: Option<String>,
        deliver: Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>,
    );
    /// What the picker `instance` opens as picks from (`opening-kind.picker`).
    fn picker(&self, instance: EditorInstanceId) -> be_sdk_api::OpenPicker;
    /// What the Export dialog `instance` runs, once asked (`opening-kind.export`).
    fn export_request(&self, instance: EditorInstanceId) -> Option<be_sdk_api::ExportRequest>;
    /// The origin of the page the host runs in, empty natively.
    fn page_origin(&self) -> String;
    /// Whether the host draws the command palette, not the app.
    fn host_draws_palette(&self) -> bool;
    /// Whether this device hosts `block` (`editor-event.hosting`).
    fn hosting(&self, block: Uuid) -> be_sdk_api::blocks::HostingHere;
    /// The shell asked the host to lay out as on a phone, or not.
    fn ask_phone_layout(&self, app_id: &str, instance: EditorInstanceId, on: bool);
    /// Whether `instance` is to hear it is visible to others (`editor-event.presence`).
    fn presence_wanted(&self, instance: EditorInstanceId) -> bool;
    /// Makes `instance` visible to its block's others or not, as `presence_wanted` answers.
    fn want_presence(&self, instance: EditorInstanceId, visible: bool);
    /// Where the person's focus is, as the host has it.
    fn focus(&self) -> Focus;
    /// The shell reported where the person's focus is, which becomes the host's.
    fn set_focus(&self, focus: Focus);
}

impl Serving {
    /// The device `client_id` its instances open for, and the app's block types, kept from the
    /// first instance taken in.
    pub fn connect(&mut self, client_id: Uuid, block_types: &std::sync::Arc<AppCatalog>) {
        self.client = Some(client_id);
        if self.block_types.is_none() {
            self.block_types = Some(std::sync::Arc::clone(block_types));
        }
    }

    /// Holds each of `messages` for an instance not taken in yet until it is, and drops one for
    /// an instance that closed; hands back the rest.
    pub fn hold_unreported(&mut self, messages: Vec<Outbound>) -> Vec<Outbound> {
        let mut passed = Vec::with_capacity(messages.len());
        for message in messages {
            match message.instance() {
                Some(instance) if !message.closes() && !self.blocks.contains_key(&instance) => {
                    if !self.gone.contains(&instance) {
                        self.waiting.entry(instance).or_default().push(message);
                    }
                }
                _ => passed.push(message),
            }
        }
        passed
    }

    /// The messages held for instances taken in since.
    pub fn take_reported(&mut self) -> Vec<Outbound> {
        if self.waiting.is_empty() {
            return Vec::new();
        }
        let reported: Vec<EditorInstanceId> = self
            .waiting
            .keys()
            .copied()
            .filter(|instance| self.blocks.contains_key(instance))
            .collect();
        reported
            .into_iter()
            .flat_map(|instance| self.waiting.remove(&instance).unwrap_or_default())
            .collect()
    }

    /// Forgets what waits for `instance`, which closed and is waited for no more.
    pub fn forget_closed(&mut self, instance: EditorInstanceId) {
        self.waiting.remove(&instance);
        self.gone.insert(instance);
    }

    /// Which of its instances is the shell; whether that changed. A new shell lays out as on a
    /// phone only once it says so.
    pub fn set_shell(&mut self, shell: Option<EditorInstanceId>) -> bool {
        if self.shell == shell {
            return false;
        }
        self.shell = shell;
        self.phone_layout = false;
        true
    }

    /// Whether `instance` is the shell.
    pub fn is_shell(&self, instance: EditorInstanceId) -> bool {
        self.shell == Some(instance)
    }

    /// Whether the shell said it lays out as on a phone.
    pub fn phone_layout(&self) -> bool {
        self.phone_layout
    }

    /// What `instance` is opened as, while it is open.
    pub fn role(&self, instance: EditorInstanceId) -> Option<InstanceRole> {
        self.blocks.get(&instance).map(|blocks| blocks.role.clone())
    }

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

impl InstanceBlocks {
    /// Whether its block's content, or a block's it watches besides its own (its view's state,
    /// where the text app keeps where it was left), is attached and has yet to reach it.
    pub fn awaits_content(&self) -> bool {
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

pub struct ContentLink {
    pub content_type: Uuid,
    attached: Option<bool>,
    delivered: bool,
    /// How many times the content reached the editor after it lacked it: a `Resend` says it
    /// lacks it again (an app that starts, an editor out of step), until the answer is relayed.
    pub deliveries: u64,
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
    pub fn new(content_type: Uuid) -> Self {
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

    pub fn describe(&mut self, block: Uuid) {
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

    pub fn detach(&mut self, instance: EditorInstanceId, app: &str, block: Uuid, shown: &[Uuid]) {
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

impl InstanceBlocks {
    /// Forgets what a run of the app had of it once the app no longer has it open (it
    /// restarted, or it was closed there to open as another kind), so it is sent its content
    /// and blocks afresh.
    pub fn forget_run(
        &mut self,
        host: &impl ServingHost,
        app_id: &str,
        instance: EditorInstanceId,
    ) {
        self.heads = Heads::default();
        self.members = Members::default();
        // The old app's previews close with it: the new one numbers its ops afresh, so a
        // preview kept here could answer to an op of the new app's.
        for (_, preview) in self.revision_previews.drain() {
            if let Some(block) = preview.block() {
                be_host_stack::revisions::release(block);
            }
        }
        host.emit(app_id, instance, ServedEvent::ArtifactWatch(Vec::new()));
        self.held.clear();
        self.shows.clear();
        self.blocks_due = true;
        self.version_sent = None;
        self.state.reported_size = None;
        for link in self.content.iter_mut().chain(self.watched.values_mut()) {
            link.delivered = false;
        }
        self.stale = true;
    }

    /// Lets go of what it held of the stack once it closed: its links detach, saying goodbye to
    /// what it showed, and its revision previews close.
    pub fn let_go(&mut self, instance: EditorInstanceId, app_id: &str) {
        let shown: Vec<(Uuid, Uuid)> = self.shown.iter().copied().collect();
        let shown_on = |block: Uuid| -> Vec<Uuid> {
            shown
                .iter()
                .filter(|(on, _)| *on == block)
                .map(|(_, kind)| *kind)
                .collect()
        };
        if let Some(block) = self.role.block()
            && let Some(link) = self.content.as_mut()
        {
            link.detach(instance, app_id, block.id, &shown_on(block.id));
        }
        for (block, link) in &mut self.watched {
            link.detach(instance, app_id, *block, &shown_on(*block));
        }
        for preview in self.revision_previews.values() {
            if let Some(block) = preview.block() {
                be_host_stack::revisions::release(block);
            }
        }
    }

    pub fn new(role: InstanceRole) -> Self {
        roles_changed();
        Self {
            role: role.clone(),
            state: InstanceState::default(),
            made: HashSet::default(),
            joined: false,
            heads: Heads::default(),
            members: Members::default(),
            revision_previews: HashMap::default(),
            listed_revisions: services::ListedRevisions::default(),
            watched: HashMap::default(),
            shown: be_lib_stable_hash::HashSet::default(),
            held: be_sdk_app_host::blocks::EditorBlocks::default(),
            shows: Vec::new(),
            blocks_due: true,
            searches: std::collections::BTreeMap::new(),
            searches_due: true,
            version_sent: None,
            stale: true,
            content: match &role {
                // A host component is attached to its block's replica as an editor is.
                InstanceRole::Editor(_, block) | InstanceRole::Host(_, block) => {
                    own_content_type(*block).map(ContentLink::new)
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

pub fn own_content_type(block: EditorBlock) -> Option<Uuid> {
    be_host_stack::provided(block.block_type).then_some(block.block_type)
}

impl InstanceBlocks {
    pub fn offer_blocks(&mut self, scope: Option<be_host_stack::Scope>) {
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
                Serving::translated(scope, false, |visit| {
                    for block in blocks.iter_mut() {
                        block.visit_block_ids(visit);
                    }
                });
            }
            self.held
                .offer(Subject::Blocks(query), &BlockValue::Blocks(answer));
        }
    }

    pub fn offer_searches(&mut self, scope: Option<be_host_stack::Scope>) {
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
            Serving::translated(scope, false, |visit| results.visit_block_ids(visit));
            self.held.offer_search(op, &results);
        }
    }

    pub fn search_asks(&self) -> Vec<be_host_stack::SearchAsk> {
        let mut asks: Vec<_> = self.searches.values().cloned().collect();
        asks.sort();
        asks.dedup();
        asks
    }

    pub fn wants(&self) -> Vec<be_host_stack::Query> {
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
    pub fn versions_wanted(&self) -> Vec<(Uuid, Uuid)> {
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

    pub fn offer_version(&mut self) {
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
    pub fn offer_members(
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

    pub fn shown_on(&self, block: Uuid) -> Vec<Uuid> {
        self.shown
            .iter()
            .filter(|(shown, _)| *shown == block)
            .map(|(_, kind)| *kind)
            .collect()
    }

    pub fn reattach(&mut self, instance: EditorInstanceId) {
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
    pub fn offer_histories(&mut self) {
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

    pub fn name_content(&mut self) {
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

pub fn allowed(url: &str, hosts: &[String]) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    hosts
        .iter()
        .any(|allowed| allowed == be_sdk_manifest::ANY_HOST || allowed == host)
}

pub fn head_value(head: crate::heads::Head) -> BlockValue {
    BlockValue::Head(head.map_err(be_sdk_api::Failure::Failed))
}

/// Whether this account may change `block`.
fn editable(block: Uuid) -> bool {
    be_host_stack::access(block).can_edit()
}

/// Whether this account may read `block`.
fn can_view(block: Uuid) -> bool {
    be_host_stack::access(block).can_view()
}

impl Serving {
    fn replica_frame(&mut self, instance: EditorInstanceId, block: Uuid, frame: Vec<u8>) -> bool {
        let editable = editable(block);
        let viewable = be_host_stack::may_load(block);
        let Some(entry) = self.blocks.get_mut(&instance) else {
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
            be_host_stack::from_editor(block, instance.0, &self.app_id, &frame);
        }
        true
    }

    pub fn touch(&mut self, changes: &be_host_stack::Changes) {
        for entry in self.blocks.values_mut() {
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
}

#[cfg(test)]
mod tests;
