//! What the block stack's instance reaches of a host for the editors it serves
//! (`InstanceHost`), and how it acts on what they raise (`act`), as be-host acts on what a
//! root's editors raise.

use std::{cell::RefCell, rc::Rc};

use be_host_stack::Device;
use be_sdk_api::{BlockCommand, Definitions, EditorInstanceId, KeptStorage};
use uuid::Uuid;

use std::sync::Arc;

use be_sdk_manifest::AppManifest;

use crate::hosting::{HostRunner, Opening};
use crate::served_app::ServedApp;
use crate::serving::{EditorBlock, FileSaver, InstanceRole, ServedEvent, ServingHost};

/// What the editors of a `StackEditors` raised (`ServingHost::emit`), by editor, until its next
/// step acts on it: held by it and the `InstanceHost` of each app it serves.
pub type Raised = Rc<RefCell<Vec<(EditorInstanceId, ServedEvent)>>>;

/// Which blocks this device hosts and keeps hosting, as its `Hosts` last told
/// (`HostRunner::set_hosting`), which every editor is told of its own block: held by the
/// `StackEditors` and the `InstanceHost` of each app it serves.
pub type Hosting = Rc<RefCell<be_lib_stable_hash::HashMap<Uuid, be_sdk_api::blocks::HostingHere>>>;

/// What the `InstanceHost` of every app the stack's instance serves shares: where the person's
/// focus is, which the shell sets and every editor hears, one focus for all; and what
/// each dialog it opened runs (`dialogs::Dialog`), by its editor: a picker's picks and an Export
/// dialog's request, which its host answers.
#[derive(Clone, Default)]
pub struct Shared {
    pub focus: Rc<RefCell<Option<be_sdk_api::Focus>>>,
    pub dialogs: Rc<RefCell<be_lib_stable_hash::HashMap<EditorInstanceId, crate::dialogs::Dialog>>>,
}

/// What acting on what an editor raised reaches (`act`): the stack's instance's editors and
/// block stack, or a test's.
pub trait RaisedTargets {
    /// Has the editor that handles show requests from `from` (the root's instance and the
    /// editor) show `request`.
    fn show_block(&mut self, from: Option<(u64, u64)>, request: be_sdk_api::blocks::OpenRequest);
    /// Shows `dialog` for `block` in the session's shell, trying the asker's app `from` (the
    /// root's instance) first. Answers whether a shell showed it.
    fn show_dialog(
        &mut self,
        from: Option<u64>,
        block: Uuid,
        dialog: be_sdk_api::ShellDialog,
    ) -> bool;
    /// Shows `block`'s history at `commit` in the session's shell, as `show_dialog`.
    fn show_history(
        &mut self,
        from: Option<(u64, u64)>,
        block: Uuid,
        commit: Option<[u8; 32]>,
    ) -> bool;
    /// Asks the person whether to leave `block`.
    fn leave(&mut self, block: Uuid);
    /// Keeps hosting `block` after its editors close, or no longer (Keep hosting).
    fn keep_hosting(&mut self, block: Uuid, keep: bool);
    /// The blocks the editor `from` (the root's instance and the editor) watches the
    /// `artifact` of now.
    fn watch_artifacts(&mut self, from: (u64, u64), blocks: Vec<Uuid>);
    /// How making an artifact again went, as the exporter `from` answered.
    fn artifact_outcome(&mut self, from: (u64, u64), outcome: Result<(), String>);
    /// Makes the artifact `block` again, or unlinks it from its source.
    fn artifact(&mut self, block: Uuid, action: be_sdk_api::ArtifactAction);
    /// The block the editor `editor` (the root's instance and the editor) shows.
    fn block_of(&self, editor: (u64, u64)) -> Option<Uuid>;
    /// Queues `command`, one of the transfers of blocks between containers
    /// (`crate::transfers::is_transfer`), on `block`, which the editor `from` asked for and the
    /// stack runs as it steps.
    fn transfer(&mut self, from: Option<(u64, u64)>, block: Uuid, command: BlockCommand);
    /// Has the transfers hear what the editor `from` says of its own changes.
    fn changes(&mut self, from: Option<(u64, u64)>, changes: crate::transfers::Changes);
    /// Has the editor that handles dialogs around `editor`, which asked to close itself and is
    /// not the session's, ask the person whether to close it (`ShellDialog::Close`), as be-host
    /// asks for its own editors. Answers whether one asks.
    fn ask_to_close(&mut self, editor: (u64, u64)) -> bool;
    /// Whether `editor` is the session's editor, the shell.
    fn is_shell(&self, editor: (u64, u64)) -> bool;
    /// The session's editor closed itself: the root closes the host (`editor-asks`).
    fn close_session(&mut self);
    /// The editor `from` asked to close the editor showing `block`: one it placed, or any for
    /// the shell, as be-host lets its own (`may_close`), which the root lets go of the place
    /// of (`editor-asks`). Answers whether one was.
    fn close_placed(&mut self, from: (u64, u64), block: Uuid) -> bool;
}

/// Acts on `event`, which the editor `from` (the root's instance and the editor) raised: a
/// block it opens goes to the editor that handles show requests; a share, export or history
/// dialog shows in the session's shell; undo and redo go to the stack where the account may
/// edit the block; leaving it is asked of the person, and so is closing an editor that asks
/// to close itself, by what places it; the transfers of blocks between containers are queued
/// for the stack to run. Closing the session or another's editor waits for the root to hear it
/// (`editor-asks`).
pub fn act(from: Option<(u64, u64)>, event: ServedEvent, targets: &mut impl RaisedTargets) {
    let app = from.map(|(instance, _)| instance);
    match event {
        ServedEvent::OpenBlock(request) => targets.show_block(from, request),
        ServedEvent::ArtifactWatch(blocks) => {
            if let Some(from) = from {
                targets.watch_artifacts(from, blocks);
            }
        }
        ServedEvent::ArtifactOutcome(outcome) => {
            if let Some(from) = from {
                targets.artifact_outcome(from, outcome);
            }
        }
        ServedEvent::Changes(changes) => targets.changes(from, changes),
        ServedEvent::Command { block, command } => match command {
            // Apps are trusted, so not scoped to the blocks the editor shows: each is refused
            // unless the account may edit what it changes (projects/be3/guides/apps/host_services.md).
            command if crate::transfers::is_transfer(&command) => {
                targets.transfer(from, block, command);
            }
            BlockCommand::Share => {
                if !targets.show_dialog(app, block, be_sdk_api::ShellDialog::Share) {
                    eprintln!("be-host-stack: no shell is open to share block {block}");
                }
            }
            BlockCommand::Export(request) => {
                if !targets.show_dialog(app, block, be_sdk_api::ShellDialog::Export(request)) {
                    eprintln!("be-host-stack: no shell is open to export block {block}");
                }
            }
            BlockCommand::History(commit) => {
                if !targets.show_history(from, block, commit) {
                    eprintln!("be-host-stack: no shell is open to show {block}'s history");
                }
            }
            BlockCommand::Leave => targets.leave(block),
            BlockCommand::Artifact { action } => targets.artifact(block, action),
            // Only an editor of the block keeps hosting it.
            BlockCommand::KeepHosting(keep) => {
                if let Some(editor) = from
                    && targets.block_of(editor) == Some(block)
                {
                    targets.keep_hosting(block, keep);
                }
            }
            // The session's editor closing itself closes the host, through the root; another
            // closing itself is asked about by what places it; one closing an editor it placed,
            // or the shell closing any, has the root let go of its place.
            BlockCommand::CloseEditor => {
                let Some(editor) = from else {
                    return;
                };
                if targets.block_of(editor) != Some(block) {
                    if !targets.close_placed(editor, block) {
                        eprintln!(
                            "be-host-stack: no editor of block {block} is one its asker may close"
                        );
                    }
                } else if targets.is_shell(editor) {
                    targets.close_session();
                } else if !targets.ask_to_close(editor) {
                    eprintln!(
                        "be-host-stack: nothing around block {block}'s editor asks to close it"
                    );
                }
            }
            _ => {}
        },
        // The stack's instance hears it itself, for the creation it answers (`created`).
        ServedEvent::Created(_) => {}
    }
}

/// Whether `show` showed something in one of `served` (by the root's instance), trying the
/// instance `first` before the others, in their order.
pub fn first_that<T>(
    served: &mut be_lib_stable_hash::HashMap<u64, T>,
    first: Option<u64>,
    mut show: impl FnMut(&mut T) -> bool,
) -> bool {
    if let Some(first) = first
        && served.get_mut(&first).is_some_and(&mut show)
    {
        return true;
    }
    let mut others: Vec<u64> = served
        .keys()
        .copied()
        .filter(|instance| Some(*instance) != first)
        .collect();
    others.sort_unstable();
    others
        .into_iter()
        .any(|instance| served.get_mut(&instance).is_some_and(&mut show))
}

/// What the stack's instance reaches of a host for the editors it serves: the focus they set,
/// and what only the platform does (a file picked or saved, a link opened, a copy), which it
/// asks of its root (`Services`).
#[derive(Default)]
pub struct InstanceHost {
    /// The root's instance its editors run in, which names their app to the root's host.
    instance: u64,
    /// Where what its editors raise goes, for the stack to act on (`act`).
    raised: Raised,
    hosting: Hosting,
    services: crate::instance_services::Services,
    shared: Shared,
}

impl InstanceHost {
    /// A host of the editors in the root's `instance` whose raises go to `raised`, which tells
    /// them what `hosting` says this device hosts, and whose editors ask the platform through
    /// `services`, all of which its `StackEditors` holds.
    pub fn new(
        instance: u64,
        raised: Raised,
        hosting: Hosting,
        services: crate::instance_services::Services,
        shared: Shared,
    ) -> Self {
        Self {
            instance,
            raised,
            hosting,
            services,
            shared,
        }
    }
}

impl ServingHost for InstanceHost {
    fn emit(&self, _: &str, instance: EditorInstanceId, event: ServedEvent) {
        self.raised.borrow_mut().push((instance, event));
    }

    fn copying(&self, instance: EditorInstanceId, copy: u64) {
        self.services.copying(instance, copy);
    }

    fn copy(&self, instance: EditorInstanceId, copied: be_sdk_api::shell_types::CopiedItems) {
        self.services.copy(instance, copied);
    }

    fn pick_file(
        &self,
        instance: EditorInstanceId,
        filter: be_sdk_api::FileFilter,
        withdrawn: Box<dyn Fn() -> bool>,
        deliver: Box<dyn FnOnce(be_sdk_api::StoredPick)>,
    ) {
        self.services.pick(instance, filter, withdrawn, deliver);
    }

    fn file_saver(&self, instance: EditorInstanceId) -> FileSaver {
        self.services.saver(instance)
    }

    /// Asked of the root, whose host's platform turns them on or off.
    fn set_push_device(
        &self,
        instance: EditorInstanceId,
        on: bool,
        deliver: Box<dyn FnOnce(Result<(), String>)>,
    ) {
        self.services.set_push_device(instance, on, deliver);
    }

    /// Asked of the root, whose host is the one a browser keeps the storage of.
    fn keep_storage(
        &self,
        instance: EditorInstanceId,
        ask: bool,
        deliver: Box<dyn FnOnce(Result<KeptStorage, String>)>,
    ) {
        self.services.keep_storage(instance, ask, deliver);
    }

    /// Asked of the root, which opens it as an app's link: why it could not reaches the person
    /// as its host's notice, so the editor hears it opened.
    fn open_link(&self, instance: EditorInstanceId, url: &str) -> Result<(), String> {
        self.services.open_link(instance, url);
        Ok(())
    }

    /// Asked of the root (`be3:stack`'s `services`), whose host reads it from what it staged: a
    /// guest fetches no app.
    fn read_data(
        &self,
        app_id: &str,
        _: EditorInstanceId,
        path: Option<String>,
        deliver: Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>,
    ) {
        let (instance, app) = (self.instance, app_id.to_owned());
        be_wasm_ops::guest::spawn(async move {
            let read = be_wasm_stack_api::services::guest::read_data(instance, app, path).await;
            deliver(read.unwrap_or_else(|error| Err(format!("the root answered {error:?}"))));
            be_host_base::host::wake();
        });
    }

    /// Asked of the root, which reads the dictionary from what its host staged.
    fn look_up(
        &self,
        app_id: &str,
        text: String,
        deliver: Box<dyn FnOnce(Result<Definitions, String>) + Send>,
    ) {
        let (instance, app) = (self.instance, app_id.to_owned());
        be_wasm_ops::guest::spawn(async move {
            let said = be_wasm_stack_api::services::guest::look_up(instance, app, text).await;
            deliver(said.unwrap_or_else(|error| Err(format!("the root answered {error:?}"))));
            be_host_base::host::wake();
        });
    }

    fn picker(&self, instance: EditorInstanceId) -> be_sdk_api::OpenPicker {
        match self.shared.dialogs.borrow().get(&instance) {
            Some(crate::dialogs::Dialog::Picker(picker)) => picker.clone(),
            _ => be_sdk_api::OpenPicker {
                filter: Default::default(),
                parent: be_sdk_api::BlockParent::Root,
                sheet: None,
            },
        }
    }

    fn export_request(&self, instance: EditorInstanceId) -> Option<be_sdk_api::ExportRequest> {
        match self.shared.dialogs.borrow().get(&instance) {
            Some(crate::dialogs::Dialog::Export(_, request)) => Some(request.clone()),
            _ => None,
        }
    }

    fn page_origin(&self) -> String {
        String::new()
    }

    /// Its editors run in the root, which draws the one palette (`root.palette`).
    fn host_draws_palette(&self) -> bool {
        true
    }

    fn hosting(&self, block: Uuid) -> be_sdk_api::blocks::HostingHere {
        self.hosting
            .borrow()
            .get(&block)
            .copied()
            .unwrap_or(be_sdk_api::blocks::HostingHere::No)
    }

    fn focus(&self) -> Option<be_sdk_api::Focus> {
        self.shared.focus.borrow().clone()
    }
}

/// The headless editors the stack's instance wants its root to run (`be3:stack`'s `headless`):
/// the host components its `Hosts` started, by key, each open once the root opened it
/// (`open`).
#[derive(Default)]
pub struct Headless(std::collections::BTreeMap<u64, HeadlessEditor>);

/// A headless editor the instance wants the root to run: a host component the hosts started,
/// the exporter of an artifact an editor watches, or the commands a task is to run.
struct HeadlessEditor {
    app: Arc<AppManifest>,
    kind: Kind,
    /// The root's instance it was opened in.
    opened_in: Option<u64>,
    /// Why its app failed, once the root said it did (`failed`).
    failed: Option<String>,
}

/// What a headless editor does.
enum Kind {
    /// The host component `host` of its app, on `block`.
    Host {
        host: Uuid,
        block: EditorBlock,
    },
    Exporter(Exporter),
    Command(Command),
}

/// What makes a dynamic artifact: the editor of its app that exports `source` (its type's
/// default) with `exporter`, into `block`, from the settings `data` it opens with.
#[derive(Clone)]
pub struct Exporter {
    pub editor: Uuid,
    pub block: EditorBlock,
    pub source: Uuid,
    pub exporter: String,
    pub data: Vec<u8>,
}

/// An app's commands, opened as its `editor` of `block`.
pub struct Command {
    pub editor: Uuid,
    pub block: EditorBlock,
    /// Why the stack will not have them on it, which is what opening them answers: their root
    /// hears of no block but by that.
    pub refused: Option<String>,
}

impl Headless {
    /// Wants the exporter `exporter` of `app` run as the headless editor `key`, once.
    pub fn want_exporter(&mut self, key: u64, app: Arc<AppManifest>, exporter: Exporter) {
        self.0.entry(key).or_insert(HeadlessEditor {
            app,
            kind: Kind::Exporter(exporter),
            opened_in: None,
            failed: None,
        });
    }

    /// Wants the commands of `app` run as the headless editor `key`, once.
    pub fn want_command(&mut self, key: u64, app: Arc<AppManifest>, command: Command) {
        self.0.entry(key).or_insert(HeadlessEditor {
            app,
            kind: Kind::Command(command),
            opened_in: None,
            failed: None,
        });
    }

    /// Wants the exporters `keep` keeps and no others, closing those that were open.
    pub fn retain_exporters(
        &mut self,
        served: &mut be_lib_stable_hash::HashMap<u64, ServedApp<InstanceHost>>,
        keep: impl Fn(u64) -> bool,
    ) {
        self.0.retain(|key, headless| {
            if !matches!(headless.kind, Kind::Exporter(_)) || keep(*key) {
                return true;
            }
            if let Some(app) = headless
                .opened_in
                .and_then(|instance| served.get_mut(&instance))
            {
                app.close(EditorInstanceId(*key));
            }
            false
        });
    }

    /// Whether the headless editor `key` is wanted.
    pub fn wants(&self, key: u64) -> bool {
        self.0.contains_key(&key)
    }

    /// The root's instance the headless editor `key` was opened in, and whether its app failed.
    pub fn state(&self, key: u64) -> Option<(Option<u64>, bool)> {
        self.0
            .get(&key)
            .map(|headless| (headless.opened_in, headless.failed.is_some()))
    }

    /// The headless editors wanted, as `be3:stack` lists them.
    pub fn listed(&self) -> Vec<be_wasm_stack_api::HeadlessEditor> {
        self.0
            .iter()
            .map(|(key, headless)| be_wasm_stack_api::HeadlessEditor {
                key: *key,
                app: headless.app.identity.id.clone(),
                module: match (&headless.kind, &headless.app.commands) {
                    (Kind::Command(_), Some(commands)) => commands.module.clone(),
                    _ => headless.app.entry_point.clone(),
                },
                role: match &headless.kind {
                    Kind::Host { host, block } => be_wasm_stack_api::HeadlessRole::Host {
                        block: block.id,
                        host: *host,
                    },
                    Kind::Exporter(exporter) => be_wasm_stack_api::HeadlessRole::Exporter {
                        block: exporter.block.id,
                    },
                    Kind::Command(command) => be_wasm_stack_api::HeadlessRole::Command {
                        block: command.block.id,
                    },
                },
            })
            .collect()
    }

    /// Opens the headless editor `key` in the root's `instance`, for `device`, in
    /// the `ServedApp` of that instance among `served` (`make` one for an instance it serves
    /// nothing in yet).
    pub fn open(
        &mut self,
        served: &mut be_lib_stable_hash::HashMap<u64, ServedApp<InstanceHost>>,
        instance: u64,
        key: u64,
        device: Device,
        make: impl FnOnce(&AppManifest) -> ServedApp<InstanceHost>,
    ) -> Result<be_wasm_stack_api::OpenedEditor, String> {
        let Some(headless) = self.0.get_mut(&key) else {
            return Err("the stack wants no headless editor of that key".to_owned());
        };
        if headless.opened_in.is_some() {
            return Err("the headless editor is open already".to_owned());
        }
        let app = served
            .entry(instance)
            .or_insert_with(|| make(&headless.app));
        // An instance runs one app: another app's editors run in another instance.
        if app.app_id() != headless.app.identity.id {
            return Err(format!(
                "the root's instance runs {}, not {}",
                app.app_id(),
                headless.app.identity.id
            ));
        }
        match &headless.kind {
            Kind::Command(command) => {
                if let Some(why) = &command.refused {
                    return Err(why.clone());
                }
                app.open(
                    EditorInstanceId(key),
                    InstanceRole::Editor(command.editor, command.block),
                    device,
                );
                app.unattended(EditorInstanceId(key));
            }
            Kind::Host { host, block } => app.open(
                EditorInstanceId(key),
                InstanceRole::Host(*host, *block),
                device,
            ),
            Kind::Exporter(exporter) => app.open_artifact(
                EditorInstanceId(key),
                InstanceRole::Artifact(exporter.editor, exporter.block, exporter.source),
                &exporter.exporter,
                &exporter.data,
                device,
            ),
        }
        headless.opened_in = Some(instance);
        Ok(be_wasm_stack_api::OpenedEditor {
            editor: key,
            name: headless.app.identity.name.clone(),
        })
    }

    /// Takes in that the root's app for the headless editor `key` failed for `why`: one not opened yet
    /// fails to open (`Opening::Failed`), and one that ran ends as its instance is let go of.
    pub fn failed(&mut self, key: u64, why: String) {
        if let Some(headless) = self.0.get_mut(&key) {
            headless.failed = Some(why);
        }
    }

    /// Takes in that the headless editor `key`, open, closed: its app stopped, as it is wanted
    /// still.
    pub fn closed(&mut self, key: u64) {
        if let Some(headless) = self.0.get_mut(&key) {
            headless.opened_in = None;
        }
    }
}

/// The root, as what runs the host components of the stack's instance (`HostRunner`): each
/// one the hosts start is a headless editor the root is asked to run (`Headless`), open once
/// the root opened it.
pub struct Runner<'a> {
    /// The blocks the editors the instance opened show.
    pub editing: Vec<Uuid>,
    pub headless: &'a mut Headless,
    pub served: &'a mut be_lib_stable_hash::HashMap<u64, ServedApp<InstanceHost>>,
    /// The last editor the instance opened, whose ids the components' count on from.
    pub last_editor: &'a mut u64,
    pub hosting: &'a Hosting,
}

impl HostRunner for Runner<'_> {
    fn editing_and_hosting(&self) -> (Vec<EditorBlock>, Vec<EditorInstanceId>) {
        let editing = self
            .editing
            .iter()
            .filter_map(|block| {
                Some(EditorBlock {
                    id: *block,
                    block_type: be_host_stack::node(*block)?.content_type,
                    view_block: None,
                })
            })
            .collect();
        let hosting = self
            .headless
            .0
            .iter()
            .filter(|(key, headless)| {
                matches!(headless.kind, Kind::Host { .. })
                    && headless.opened_in.is_some_and(|instance| {
                        self.served
                            .get(&instance)
                            .is_some_and(|app| app.is_open(EditorInstanceId(**key)))
                    })
            })
            .map(|(key, _)| EditorInstanceId(*key))
            .collect();
        (editing, hosting)
    }

    fn next_instance(&mut self) -> EditorInstanceId {
        *self.last_editor += 1;
        EditorInstanceId(*self.last_editor)
    }

    fn open(
        &mut self,
        app: &Arc<AppManifest>,
        host: Uuid,
        block: EditorBlock,
        instance: EditorInstanceId,
    ) -> Opening {
        let headless = self
            .headless
            .0
            .entry(instance.0)
            .or_insert_with(|| HeadlessEditor {
                app: Arc::clone(app),
                kind: Kind::Host { host, block },
                opened_in: None,
                failed: None,
            });
        match (headless.failed.is_some(), headless.opened_in) {
            (true, _) => Opening::Failed,
            (false, Some(_)) => Opening::Ready,
            (false, None) => Opening::Starting,
        }
    }

    fn failure(&self, instance: EditorInstanceId) -> String {
        self.headless
            .0
            .get(&instance.0)
            .and_then(|headless| headless.failed.clone())
            .unwrap_or_else(|| "its app closed it".to_owned())
    }

    fn close(&mut self, _: &Arc<AppManifest>, instance: EditorInstanceId) {
        let Some(headless) = self.headless.0.remove(&instance.0) else {
            return;
        };
        if let Some(app) = headless
            .opened_in
            .and_then(|opened_in| self.served.get_mut(&opened_in))
        {
            app.close(instance);
        }
    }

    fn set_hosting(&mut self, block: Uuid, hosting: be_sdk_api::blocks::HostingHere) {
        let mut held = self.hosting.borrow_mut();
        match hosting {
            be_sdk_api::blocks::HostingHere::No => held.remove(&block),
            hosting => held.insert(block, hosting),
        };
    }
}

/// An artifact's session in the stack's instance (be-host-blocks' `ArtifactSession`): its
/// exporter runs as the headless editor `key` the root opens (`Headless`), which this asks for
/// once it is started, and polls through `ArtifactCx`. What it asks of the exporter (new
/// settings, making it again) waits for the instance to hand on (`take_asked`).
pub struct InstanceArtifact {
    key: u64,
    app: Arc<AppManifest>,
    exporter: Exporter,
    /// The settings it was last polled with that its exporter was not handed yet.
    settings: Option<Vec<u8>>,
    /// The settings its exporter was last handed, which it is not handed again.
    told: Option<Vec<u8>>,
    /// Making it again, with these settings, not handed on yet: only the last asked.
    remake: Option<Vec<u8>>,
    outcome: Option<Result<(), String>>,
    regenerating: bool,
    /// Why its exporter last said it could not make the artifact again.
    failure: Option<String>,
}

/// Has each artifact's session want its exporter run (`Headless`), hands on what it asked of
/// it once its exporter is open, and lets go of the exporters no session wants any more,
/// closing them where they run: what the instance does each step, once its sessions polled.
pub fn serve_exporters(
    artifacts: &mut crate::artifacts::Artifacts<InstanceArtifact>,
    headless: &mut Headless,
    served: &mut be_lib_stable_hash::HashMap<u64, ServedApp<InstanceHost>>,
) {
    let mut keys = std::collections::BTreeSet::new();
    for session in artifacts.sessions_mut() {
        keys.insert(session.key());
        session.want(headless);
        let opened_in = headless
            .state(session.key())
            .and_then(|(opened_in, _)| opened_in);
        let Some(app) = opened_in.and_then(|instance| served.get_mut(&instance)) else {
            continue;
        };
        let editor = EditorInstanceId(session.key());
        for asked in session.take_asked() {
            match asked {
                Asked::Settings(data) => {
                    app.artifact_settings(editor, &data);
                }
                Asked::Regenerate(data) => {
                    app.regenerate_artifact(editor, &data);
                }
            }
        }
    }
    headless.retain_exporters(served, |key| keys.contains(&key));
}

/// What an artifact's session asks of its exporter, handed on by the instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Make it with these settings, once they changed.
    Settings(Vec<u8>),
    /// Make it again with these settings.
    Regenerate(Vec<u8>),
}

/// What an artifact's session in the instance reads its exporter through: the headless
/// editors and the apps the root runs them in.
pub struct ArtifactCx<'a> {
    pub headless: &'a Headless,
    pub served: &'a be_lib_stable_hash::HashMap<u64, ServedApp<InstanceHost>>,
}

impl InstanceArtifact {
    /// The session of an artifact whose exporter `exporter` of `app` runs as the headless
    /// editor `key`.
    pub fn new(key: u64, app: Arc<AppManifest>, exporter: Exporter) -> Self {
        Self {
            key,
            app,
            exporter,
            settings: None,
            told: None,
            remake: None,
            outcome: None,
            regenerating: false,
            failure: None,
        }
    }

    /// The headless editor its exporter runs as.
    pub fn key(&self) -> u64 {
        self.key
    }

    /// Wants its exporter run among `headless`, once.
    pub fn want(&self, headless: &mut Headless) {
        headless.want_exporter(self.key, Arc::clone(&self.app), self.exporter.clone());
    }

    /// What it asked of its exporter since this was last called: the settings it makes it
    /// with, once they changed, before making it again, which however often asked is asked
    /// once, with the last settings it was asked with.
    pub fn take_asked(&mut self) -> Vec<Asked> {
        let settings = self
            .settings
            .take()
            .inspect(|data| self.told = Some(data.clone()));
        settings
            .map(Asked::Settings)
            .into_iter()
            .chain(self.remake.take().map(Asked::Regenerate))
            .collect()
    }

    /// Takes in how making it again went, as its exporter answered (`artifact-outcome`).
    pub fn heard(&mut self, outcome: Result<(), String>) {
        self.regenerating = false;
        self.outcome = Some(outcome);
    }
}

impl<'a> crate::artifacts::ArtifactSession<ArtifactCx<'a>> for InstanceArtifact {
    fn poll(&mut self, cx: &ArtifactCx<'a>, data: &[u8]) -> crate::artifacts::ArtifactStatus {
        use crate::artifacts::ArtifactStatus;
        // Settings back at what the exporter was last handed leave nothing to hand on.
        self.settings = (self.told.as_deref() != Some(data)).then(|| data.to_vec());
        let (opened_in, failed) = cx.headless.state(self.key).unwrap_or((None, false));
        if failed {
            self.regenerating = false;
            return ArtifactStatus::Failed("its exporter's app failed".to_owned());
        }
        let Some(app) = opened_in.and_then(|instance| cx.served.get(&instance)) else {
            return ArtifactStatus::Starting;
        };
        let editor = EditorInstanceId(self.key);
        // A remake that failed as the source changed, which no one asked for, or the next
        // that worked, reads as an outcome too.
        let said = app.said(editor);
        let failure = said.and_then(|said| said.artifact_failure.clone());
        if failure != self.failure {
            self.failure.clone_from(&failure);
            self.regenerating = false;
            self.outcome = Some(failure.map_or(Ok(()), Err));
        }
        match said.and_then(|said| said.artifact.clone()) {
            Some(be_sdk_api::ArtifactDescription::Described(summary)) => {
                ArtifactStatus::Described(summary)
            }
            Some(be_sdk_api::ArtifactDescription::Unreadable(error)) => {
                self.regenerating = false;
                ArtifactStatus::Failed(error)
            }
            None => {
                self.regenerating = false;
                ArtifactStatus::Starting
            }
        }
    }

    fn regenerate(&mut self, data: &[u8]) {
        self.outcome = None;
        self.regenerating = true;
        self.remake = Some(data.to_vec());
    }

    fn take_outcome(&mut self) -> Option<Result<(), String>> {
        self.outcome.take()
    }

    fn regenerating(&self) -> bool {
        self.regenerating
    }
}

#[cfg(test)]
mod tests;
