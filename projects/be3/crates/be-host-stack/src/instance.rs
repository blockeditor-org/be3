//! The block stack's instance (projects/be3/plans/host_as_platform_adapter.md, The block stack): `be3:stack` served
//! from a guest the root spawns, its stack's objects in the directory its spawner granted it
//! (`/data`) and its type modules spawned through the sandbox it was granted. The editors it opens
//! in apps the root spawned it serves through `Editors`, which be-host-blocks implements, and
//! the block stack as the person deals with it (`core`, `ask-core`, `make-secret`) through
//! `Core`, and the settings for the device itself through `Settings`, whose layers' blocks
//! its core names (`Core::settings_layers`), both of which
//! be-host-core implements, so projects/be3/crates/be-host-stack-instance, its module, builds `Stack` with
//! all three.

use std::{cell::RefCell, rc::Rc};

use be_lib_ui_types::ThemeKind;
use be_wasm_host_types::DisplayChange;
use be_wasm_host_types::{InStep, Lifecycle, Notice, ShownNotices, ViewSize};
use be_wasm_host_types::{PushEndpoint, PushService, ReceivedPush};
use be_wasm_ops::guest::{Executor, LocalFuture};
use be_wasm_stack_api::{
    BlockCatalog, CoreChanges, CoreCommand, CoreSecret, CoreView, DeviceSettings, EditorApp,
    EditorAsks, HeadlessEditor, HeadlessEditors, HostedBlock, OpenableBlock, OpenedEditor,
    PreviewedHead, PreviewedHeads, RelayedFrames, SavingState, SecretCommand, Shown, ShownChild,
    StackStateShown, StartConfig, StoredThumbnail, ThumbnailRead, stack::exports as stack,
};
use tokio::sync::oneshot;
use uuid::Uuid;

/// Where the instance keeps what the device keeps beside its blocks: its accounts, and the
/// organizations each last listed.
pub const DATA: &str = "/data";

/// `be3:stack`'s calls, answered from the stack this guest runs.
#[derive(Clone)]
pub struct Stack(Rc<Served>);

/// What the core starts with (`Core::start`): the dev workspace to open, the class a device
/// profile it makes for this device takes and the name it and the session take, as the host
/// names the device, and whether the session's editor is the desktop shell.
pub struct CoreStart {
    pub dev_workspace: Option<be_wasm_stack_api::DevWorkspace>,
    pub device: be_wasm_stack_api::DeviceClass,
    pub device_name: String,
    pub desktop: bool,
}

/// The session's block and the editor it opens in, the shell, which views the block itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Shell {
    pub session: Uuid,
    pub editor: Uuid,
}

/// The editors the stack opens in apps the root spawned and serves as be-host serves an app of
/// its own (`be3:stack`'s editor calls), each step after the stack's: be-host-blocks'
/// `StackEditors`, over its `Forwarded`.
pub trait Editors {
    /// The editor that shows `shown`, or why none does; none while the stack may yet list its
    /// block, which it is asked again for each step. The session's block opens in the `shell`.
    fn editor_of(
        &mut self,
        shown: &Shown,
        shell: Option<Shell>,
    ) -> Option<Result<EditorApp, String>>;
    /// Opens `shown`'s editor in the root's `instance`, for the device `client`, or says why
    /// not; none while the stack may yet list its block, as `editor_of`. The `shell`, the
    /// session's editor, shows the dialogs editors ask for.
    fn open_editor(
        &mut self,
        instance: u64,
        shown: &Shown,
        client: Uuid,
        shell: Option<Shell>,
    ) -> Option<Result<OpenedEditor, String>>;
    fn tell_shell(&mut self, instance: u64, editor: u64, messages: Vec<u8>);
    fn report_editor(&mut self, instance: u64, editor: u64, state: Vec<u8>);
    fn close_editor(&mut self, instance: u64, editor: u64);
    /// Lets go of every editor opened in the root's `instance`, which is gone.
    fn let_go(&mut self, instance: u64);
    fn forward(&mut self, instance: u64, frames: Vec<Vec<u8>>);
    /// The children the view `view` of an editor places, as the root shows them, whose
    /// statuses its editor is told; the `shell` is the session's editor.
    fn show_children(
        &mut self,
        instance: u64,
        editor: u64,
        view: u64,
        children: Vec<ShownChild>,
        shell: Option<Shell>,
    );
    fn tell_editor(&mut self, instance: u64, editor: u64, event: Vec<u8>);
    fn show_panel(&mut self, instance: u64, editor: u64, panel: Vec<u8>);
    fn assign_size(&mut self, instance: u64, editor: u64, size: ViewSize);
    fn dock(&mut self, instance: u64, editor: u64, updates: Vec<u8>);
    /// Acts on what the editors raised (a block one opens, a dialog it asks for), the
    /// session's editor being the one showing `showing` (the `shell`, once its editor is
    /// known), and serves the editors what the stack changed: what they sent the apps since the
    /// last step, each app's in order.
    fn step(&mut self, showing: Option<Uuid>, shell: Option<Shell>) -> Vec<RelayedFrames>;
    /// The blocks the editors asked to leave since this was last called, which the core asks
    /// the person about (`Core::ask_to_leave`).
    fn take_leaving(&mut self) -> Vec<Uuid>;
    /// The editors it wants the root to run with no view (`headless`): the host components of
    /// the blocks this device hosts.
    fn headless(&self) -> Vec<HeadlessEditor>;
    /// Opens the headless editor `key` in the root's `instance`, for the device `client`
    /// (`open-headless`).
    fn open_headless(
        &mut self,
        instance: u64,
        key: u64,
        client: Uuid,
    ) -> Result<OpenedEditor, String>;
    /// Takes in that the headless editor `key` failed, for `why` (`headless-failed`).
    fn headless_failed(&mut self, key: u64, why: String);
    /// The blocks this device keeps hosting with no editor open (`core-view.hosting`).
    fn kept_hosting(&self) -> Vec<HostedBlock>;
    /// What its editors asked of the root (`editor-asks`), with generation 0.
    fn editor_asks(&self) -> EditorAsks;
    /// Hosts `block`, of `block_type`, with no editor of it open (`core-command.host-block`).
    fn host(&mut self, block: Uuid, block_type: Uuid);
    /// The blocks the root shows as previews (`previewed-heads`), each once.
    fn previewed(&self) -> std::collections::BTreeSet<Uuid>;
    /// Stops hosting `block`, kept hosting (`core-command.stop-hosting`).
    fn stop_hosting(&mut self, block: Uuid);
    /// Why its editors' work keeps a driver waiting (`in-step.busy`): the transfers of blocks
    /// they asked for, and the artifacts they watch being made again, under way.
    fn busy(&self) -> Vec<String>;
    /// As the stack starts (`start`): whether the session's editor is the desktop shell
    /// (`StartConfig`'s `desktop`).
    fn start(&mut self, desktop: bool);
    /// Each editor it opened, as drive's `running` lists it (`in-step.running`).
    fn running(&self) -> Vec<String>;
    /// The catalog of the apps staged on this device (`block-types`), its generation for the
    /// instance to count: none while the apps staged are those it was last read from.
    fn changed_block_types(&mut self) -> Option<BlockCatalog>;
    /// The blocks quick open offers for `text` (`find-blocks`), or none until the search index
    /// answered it, which is wanted until then and is asked again for each step.
    fn find_blocks(&mut self, text: &str) -> Option<Vec<OpenableBlock>>;
    /// Opens `block` as the editor `from` (the root's instance and the editor) asked to, or as
    /// the session's editor would for none: the nearest editor placing it that shows blocks
    /// shows it, the session's editor being the one showing `showing`.
    fn open_block(&mut self, from: Option<(u64, u64)>, block: OpenableBlock, showing: Option<Uuid>);
    /// Asks the stack to list `block` at its next step, as it lists those editors are asked
    /// for (a pressed notification's, `open-pushed`).
    fn want_listed(&mut self, block: Uuid);
}

/// The block stack as the person deals with it: its accounts, organizations, keys and what
/// they share, which `core`, `ask-core` and `make-secret` answer from: be-host-core's state
/// (`StackState`), which this crate cannot link, as the stack's instance keeps it
/// (projects/be3/crates/be-host-stack-instance).
pub trait Core {
    /// What the stack shows the person now (`core`), built only once something it shows may have
    /// changed since it was last asked: none when nothing did.
    fn view(&mut self) -> Option<CoreView>;
    /// Does what the person asked (`ask-core`).
    fn ask(&mut self, command: CoreCommand);
    /// Starts making the secret `command` asks for, which `answer` hands over by `id` once
    /// made (`step`), saying whether it was still waited for.
    fn make_secret(&mut self, id: u64, command: SecretCommand, answer: &mut Answer<'_>);
    /// Takes in what the step brought it (its requests' answers), handing over through `answer`
    /// the secrets made since.
    fn step(&mut self, answer: &mut Answer<'_>);
    /// This device's id among its account's devices, which an editor opens with.
    fn client(&self) -> Result<Uuid, String>;
    /// The browser sign-in pages it asked to open since this was last called, oldest first
    /// (`sign-in-pages`).
    fn sign_in_pages(&mut self) -> Vec<String>;
    /// Lets go of the notice `id` (`dismiss-notice`): an account's notice from the server it
    /// dismisses there too.
    fn dismiss_notice(&mut self, id: u64);
    /// Starts the block stack for the account and organization the person has open, and from
    /// then on for whichever they open (`start`), until `stop`: the account's token and identity
    /// stay with the core. `CoreStart` says what it opens first and how.
    fn start(&mut self, start: CoreStart);
    /// Starts no block stack from now on (`stop`), which the instance stops having saved what it
    /// held: the run ends clean.
    fn stop(&mut self);
    /// The session's block, once listed (`core-view`'s `showing`): its editor is the shell.
    fn showing(&self) -> Option<Uuid>;
    /// The editor the session's block `session` opens in: the one it names, else the
    /// device's shell.
    fn session_editor(&self, session: Uuid) -> Option<Uuid>;
    /// Asks the person whether to leave `block`, which an editor asked to (`core-view`'s
    /// `leaving`), unless it asks about another already.
    fn ask_to_leave(&mut self, block: Uuid);
    /// The blocks of the settings' layers that the account's settings at the root name for this
    /// device, which `Settings` holds: none until they are read, and once the stack stopped,
    /// which leaves the settings as they were.
    fn settings_layers(&self) -> Option<SettingsLayers>;
    /// Makes the block of this device's own display settings, which `settings_layers` names once
    /// its profile does. Asked until it does, it makes one.
    fn make_display_layer(&mut self);
    /// The message a push sealed to this device's keys holds, or none for one to drop
    /// (`device_push::unseal`): the keys and the pushes shown are the core's account store's.
    fn unseal_push(&mut self, sealed: &[u8], now: i64) -> Option<be_block_protocol::PushMessage>;
    /// The notification for a push its stack could not open, from the refs database in the
    /// instance's directory (`device_push::open_offline`).
    fn open_offline(
        &mut self,
        message: &be_block_protocol::PushMessage,
    ) -> crate::device_push::Shown;
    /// Keeps the address a distributor gave this device for its pushes, or that it took it back,
    /// answering what the server is to be told (`device_push::keep_address`).
    fn keep_push_address(
        &mut self,
        address: Option<String>,
    ) -> Result<crate::device_push::Registration, String>;
    /// The address this device's endpoint is registered at now (a browser's subscription, as
    /// its host registered it: `register-push`), or none once it was forgotten: its sign-out
    /// has the server forget it.
    fn note_push_address(&mut self, address: Option<String>);
}

/// The blocks of each kind of settings the device itself takes, a layer apiece.
#[derive(Clone, Copy, Default)]
pub struct SettingsLayers {
    pub display: be_block_content::Layers,
    pub input: be_block_content::Layers,
}

/// What the account's settings have this device do (`device-settings`), and what the device
/// writes to them: be-host-core's `InstanceSettings`, which this crate cannot link.
pub trait Settings {
    /// Holds the blocks of `layers`, as its core names them (`Core::settings_layers`): read as
    /// they change, and the writes on their way to a layer whose block changed let go of.
    fn hold(&mut self, layers: SettingsLayers);
    /// Whether a change to the displays waits for this device's own display settings to have a
    /// block (`Core::make_display_layer`).
    fn lacks_display_layer(&self) -> bool;
    /// Writes `change` to the layers it is kept in (`change-displays`).
    fn change_displays(&mut self, change: DisplayChange);
    /// Writes the person's theme (`set-theme`).
    fn set_theme(&mut self, theme: Option<ThemeKind>);
    /// Takes in what the stack changed: reads the layers' blocks again where they changed, and
    /// sends each the writes it does not hold yet.
    fn step(&mut self);
    /// What they have this device do now, its generation for the instance to count, if that may
    /// have changed since this was last asked.
    fn take_resolved(&mut self) -> Option<DeviceSettings>;
}

/// A pressed notification's block waiting to open (`open-pushed`).
struct Pressed {
    organization: Uuid,
    block: Uuid,
    /// When it is answered that it did not open, on the stack's clock.
    until: std::time::Duration,
    /// Whether its organization was asked to open.
    asked: bool,
    reply: oneshot::Sender<Result<(), String>>,
}

/// Hands over the secret of a `make-secret` call by its id, saying whether it was still waited
/// for: a secret nobody waits for is dropped, which zeroes it.
pub type Answer<'a> = dyn FnMut(u64, Option<CoreSecret>) -> bool + 'a;

/// Opens the core over the directory the instance was granted (`DATA`), or says why it could
/// not, which `core` shows until it can.
pub type OpenCore = Box<dyn Fn(&str) -> Result<Box<dyn Core>, String>>;

/// An ask for an editor waiting for the stack to list its block (`Editors::editor_of`).
enum Ask {
    EditorOf(Shown, oneshot::Sender<Result<EditorApp, String>>),
    Find(String, oneshot::Sender<Vec<OpenableBlock>>),
    Open(
        u64,
        Shown,
        Uuid,
        oneshot::Sender<Result<OpenedEditor, String>>,
    ),
}

struct Served {
    /// The editors it serves.
    editors: RefCell<Box<dyn Editors>>,
    /// The asks for an editor that wait for the stack to list their block.
    asks: RefCell<Vec<Ask>>,
    /// The pressed notifications' blocks that wait for their organization to open and the stack
    /// to list them (`open-pushed`).
    pressed: RefCell<Vec<Pressed>>,
    /// What the editors sent the apps that no `forwarded` call took yet.
    relayed: RefCell<Vec<RelayedFrames>>,
    /// The `forwarded` calls waiting for some.
    forwarding: RefCell<Vec<oneshot::Sender<Vec<RelayedFrames>>>>,
    /// The pages the core asked to open that no `sign-in-pages` call took yet.
    pages: RefCell<Vec<String>>,
    /// The `sign-in-pages` calls waiting for some.
    paging: RefCell<Vec<oneshot::Sender<Vec<String>>>>,
    /// Whether the person's changes are saved (`saving`).
    saving: Watch<SavingState>,
    /// What the Block Stack State panel shows (`state`), counted only while it is watched.
    state: Watch<StackStateShown>,
    /// What drive waits on of the stack (`in-step`).
    in_step: Watch<InStep>,
    /// What its editors asked of the root (`editor-asks`).
    editor_asks: Watch<EditorAsks>,
    /// The heads of the blocks shown as previews (`previewed-heads`).
    previewed_heads: Watch<PreviewedHeads>,
    /// Whether a hurried stretch is under way (`Lifecycle::Hurried` until `Unhurried`): the stack
    /// seals what its blocks owe as each step ends, and an owed seal is work to wait for.
    hurried: std::cell::Cell<bool>,
    /// The catalog of the apps staged on this device (`block-types`).
    block_types: Watch<BlockCatalog>,
    /// The editors it wants the root to run with no view (`headless`).
    headless: Watch<HeadlessEditors>,
    /// What the stack shows the person (`core`).
    core: CoreWatch,
    /// The blocks kept hosting as `core` last showed them, which the editors hold.
    hosting_shown: RefCell<Vec<be_wasm_stack_api::HostedBlock>>,
    /// The stack's notices (`notices`), be-host-base's in this guest.
    notices: Watch<ShownNotices>,
    /// The generation of be-host-base's notices `notices` last counted.
    notices_seen: std::cell::Cell<Option<u64>>,
    /// The settings the device itself takes.
    settings: RefCell<Box<dyn Settings>>,
    /// What they have it do (`device-settings`).
    device_settings: Watch<DeviceSettings>,
    /// Opens the core.
    open_core: OpenCore,
    /// The core, once a call needed it.
    core_state: RefCell<Option<Box<dyn Core>>>,
    /// Why it could not be opened, while it cannot, which `core` shows.
    unread: RefCell<Option<String>>,
    /// The `make-secret` calls waiting, by the id the core answers them by.
    secrets: RefCell<Vec<(u64, oneshot::Sender<Option<CoreSecret>>)>>,
    /// The id the next `make-secret` call is handed to the core with.
    next_secret: std::cell::Cell<u64>,
}

/// A value its spawner watches: answered once a step counted it, then each time it changes.
struct Watch<T> {
    value: RefCell<Option<T>>,
    /// The calls waiting for it to change from what they saw.
    watching: RefCell<Vec<tokio::sync::oneshot::Sender<T>>>,
}

impl<T> Default for Watch<T> {
    fn default() -> Self {
        Self {
            value: RefCell::new(None),
            watching: RefCell::new(Vec::new()),
        }
    }
}

/// A watched value's generation, which the watch counts.
trait Generations: Clone + PartialEq + 'static {
    fn generation(&self) -> u64;
    fn at(self, generation: u64) -> Self;
}

impl Generations for SavingState {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn at(self, generation: u64) -> Self {
        Self { generation, ..self }
    }
}

impl Generations for StackStateShown {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn at(self, generation: u64) -> Self {
        Self { generation, ..self }
    }
}

impl Generations for EditorAsks {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn at(self, generation: u64) -> Self {
        Self { generation, ..self }
    }
}

impl Generations for PreviewedHeads {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn at(self, generation: u64) -> Self {
        Self { generation, ..self }
    }
}

impl Generations for InStep {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn at(self, generation: u64) -> Self {
        Self { generation, ..self }
    }
}

impl Generations for HeadlessEditors {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn at(self, generation: u64) -> Self {
        Self { generation, ..self }
    }
}

impl Generations for BlockCatalog {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn at(self, generation: u64) -> Self {
        Self { generation, ..self }
    }
}

impl Generations for ShownNotices {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn at(self, generation: u64) -> Self {
        Self { generation, ..self }
    }
}

impl Generations for DeviceSettings {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn at(self, generation: u64) -> Self {
        Self { generation, ..self }
    }
}

/// What the stack shows the person (`core`), answered as what changed of it: a field that did
/// not change is not sent again.
#[derive(Default)]
struct CoreWatch {
    /// The view as last counted, and what changed in it from the generation before.
    held: RefCell<Option<(CoreView, CoreChanges)>>,
    watching: RefCell<Vec<oneshot::Sender<CoreChanges>>>,
}

impl CoreWatch {
    /// The view last counted.
    fn view(&self) -> Option<CoreView> {
        self.held.borrow().as_ref().map(|(view, _)| view.clone())
    }

    /// Counts `now`, a change if any field differs from what it held, answering those waiting
    /// with what changed. Whether it answered any.
    fn count(&self, now: CoreView) -> bool {
        let mut held = self.held.borrow_mut();
        let last = held.as_ref().map(|(view, _)| view);
        if last.is_some_and(|last| !now.differs(last)) {
            return false;
        }
        let now = CoreView {
            generation: last.map_or(0, |last| last.generation) + 1,
            ..now
        };
        let changes = now.changes_since(last);
        let watching = std::mem::take(&mut *self.watching.borrow_mut());
        let answered = !watching.is_empty();
        for watching in watching {
            let _ = watching.send(changes.clone());
        }
        *held = Some((now, changes));
        answered
    }

    /// What changed since the generation `seen`, once something did: the last change for the
    /// generation before it, every field for any other. `served` is held while it waits, so the
    /// watch is answered before it goes (`count`).
    fn get(&self, seen: u64, served: Rc<Served>) -> LocalFuture<CoreChanges> {
        if let Some((view, changes)) = &*self.held.borrow()
            && view.generation != seen
        {
            let changes = match seen + 1 == view.generation {
                true => changes.clone(),
                false => view.changes_since(None),
            };
            return Box::pin(async move { changes });
        }
        let (answer, answered) = tokio::sync::oneshot::channel();
        self.watching.borrow_mut().push(answer);
        Box::pin(async move {
            let changes = answered.await;
            drop(served);
            changes.expect("a watch is answered before it is let go of")
        })
    }
}

impl<T: Generations> Watch<T> {
    /// Counts `now`, a change if it differs from what it held, answering those waiting on it.
    /// Whether it answered any.
    fn count(&self, now: T) -> bool {
        let mut value = self.value.borrow_mut();
        let generation = value.as_ref().map_or(0, T::generation);
        if value
            .as_ref()
            .is_some_and(|value| *value == now.clone().at(generation))
        {
            return false;
        }
        let changed = now.at(generation + 1);
        let watching = std::mem::take(&mut *self.watching.borrow_mut());
        let answered = !watching.is_empty();
        for watching in watching {
            let _ = watching.send(changed.clone());
        }
        *value = Some(changed);
        answered
    }

    /// Whether a call waits for it to change, or it holds nothing yet: a value dear to read is
    /// counted only then.
    fn wanted(&self) -> bool {
        self.value.borrow().is_none() || !self.watching.borrow().is_empty()
    }

    /// The value once it differs from the generation `seen`; `served` is held while it waits,
    /// so the watch is answered before it goes (`count`).
    fn get(&self, seen: u64, served: Rc<Served>) -> LocalFuture<T> {
        if let Some(value) = &*self.value.borrow()
            && value.generation() != seen
        {
            let value = value.clone();
            return Box::pin(async move { value });
        }
        let (answer, answered) = tokio::sync::oneshot::channel();
        self.watching.borrow_mut().push(answer);
        Box::pin(async move {
            let value = answered.await;
            drop(served);
            value.expect("a watch is answered before it is let go of")
        })
    }
}

impl Stack {
    /// Serves `be3:stack`, its editors through `editors`, the settings the device itself takes through
    /// `settings` and its core through what `open_core` opens.
    pub fn new(
        editors: impl Editors + 'static,
        settings: impl Settings + 'static,
        open_core: OpenCore,
    ) -> Self {
        Self(Rc::new(Served {
            editors: RefCell::new(Box::new(editors)),
            settings: RefCell::new(Box::new(settings)),
            device_settings: Watch::default(),
            asks: RefCell::default(),
            pressed: RefCell::default(),
            relayed: RefCell::default(),
            forwarding: RefCell::default(),
            pages: RefCell::default(),
            paging: RefCell::default(),
            saving: Watch::default(),
            state: Watch::default(),
            in_step: Watch::default(),
            editor_asks: Watch::default(),
            previewed_heads: Watch::default(),
            hurried: std::cell::Cell::new(false),
            block_types: Watch::default(),
            headless: Watch::default(),
            core: CoreWatch::default(),
            hosting_shown: RefCell::default(),
            notices: Watch::default(),
            notices_seen: std::cell::Cell::new(None),
            open_core,
            core_state: RefCell::default(),
            unread: RefCell::default(),
            secrets: RefCell::default(),
            next_secret: std::cell::Cell::new(1),
        }))
    }

    /// An executor serving these calls, made once per guest since `wake` is installed for the
    /// process (be-host-base's host waker), which asks its guest's host for a step through `wake`:
    /// for work done outside a step that sends frames, and for a letter posted between steps (a
    /// request answered, the organizations listed), which the step delivers.
    pub fn executor(&self, wake: impl Fn() + Send + Sync + Clone + 'static) -> Executor {
        be_host_base::host::install_waker(wake.clone());
        let executor = be_wasm_stack_api::executor(self.clone());
        executor.set_waker(wake);
        executor
    }

    /// Steps `executor` with `inbound`, then answers the watches the step changed, sending the
    /// answers with the step: every change to the stack happens in a step of the guest, so
    /// each is seen by the step it happens in.
    pub fn step(
        &self,
        executor: &Executor,
        inbound: Vec<Vec<u8>>,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<(), String> {
        executor.step(inbound, outbound)?;
        // Each step that answered a watch may change what they watch, which the next counts.
        while self.count(executor) {
            executor.step_again(Vec::new(), outbound)?;
        }
        // What the counts sent the worker (the searches quick open asks for) woke its task,
        // which runs at the step this asks for.
        executor.ask_for_woken();
        Ok(())
    }

    /// What drive waits on of the stack now (`in-step`), with generation 0 (`Watch::count`
    /// counts it): the block store's reasons and its editors' work under way.
    fn in_step_now(&self) -> InStep {
        let editors = self.0.editors.borrow();
        let hurried = self.0.hurried.get();
        let mut busy = crate::busy(hurried);
        let transfers = editors.busy();
        let on_server = transfers.is_empty() && crate::busy_on_server(hurried);
        busy.extend(transfers);
        InStep {
            generation: 0,
            busy,
            on_server,
            unsynced: crate::unsynced(),
            connected: crate::status().connected,
            unsaved: crate::status().unsaved > 0,
            running: editors.running(),
        }
    }

    /// Takes in what the step changed and counts it in the watches, answering those waiting on
    /// them. Whether it answered any.
    fn count(&self, executor: &Executor) -> bool {
        // What the core's requests answered, which they posted in the step.
        be_host_base::host::deliver();
        let secrets = Rc::clone(&self.0);
        // A secret handed over wakes the `make-secret` call waiting on it, which the next
        // step answers.
        let mut handed = false;
        // Only a core a call opened: opening it, and trying again after it failed, is the
        // calls' (`core`, `ask-core`, `make-secret`, `open-editor`), not every pass's.
        // Entered, as what it does may start a request (listing the organizations, starting
        // the block stack).
        if let Some(core) = self.0.core_state.borrow_mut().as_mut() {
            executor.enter(|| {
                core.step(&mut |id, secret| {
                    let waited = answer_secret(&secrets, id, secret);
                    handed |= waited;
                    waited
                })
            });
            self.0.pages.borrow_mut().extend(core.sign_in_pages());
        }
        let paged = self.page();
        // While hurried, what its blocks owe is sealed as each step ends, as be-host seals on
        // each hurried frame: only when something is owed and nothing else waits.
        if self.0.hurried.get() {
            crate::seal_owed();
        }
        let saved = self.0.saving.count(saving_now());
        let stated = self.0.state.wanted() && self.0.state.count(state_now());
        let stepped = self.0.in_step.count(self.in_step_now());
        let closed = self
            .0
            .editor_asks
            .count(self.0.editors.borrow().editor_asks());
        let catalog = self.0.editors.borrow_mut().changed_block_types();
        let typed = catalog.is_some_and(|catalog| self.0.block_types.count(catalog));
        // Built only once something it shows may have changed (`Core::view`).
        let built = match (
            &mut *self.0.core_state.borrow_mut(),
            &*self.0.unread.borrow(),
        ) {
            (Some(core), _) => core.view(),
            // A device whose accounts cannot be read shows why, as adding one failing does.
            (None, Some(why)) => Some(CoreView {
                account_error: Some(why.clone()),
                ..CoreView::default()
            }),
            (None, None) => None,
        };
        // The blocks kept hosting are the editors' (their host components), shown with the rest.
        let hosting = self.0.editors.borrow().kept_hosting();
        let hosted = *self.0.hosting_shown.borrow() != hosting;
        if hosted {
            *self.0.hosting_shown.borrow_mut() = hosting.clone();
        }
        let shown = match built.or_else(|| hosted.then(|| self.0.core.view()).flatten()) {
            Some(view) => self.0.core.count(CoreView { hosting, ..view }),
            None => false,
        };
        // Read again only once they changed.
        let generation = be_host_base::notices::generation();
        let noticed = self.0.notices_seen.replace(Some(generation)) != Some(generation)
            && self.0.notices.count(notices_now());
        let held = self.hold();
        let asked = self.ask_editors();
        let pressed = self.open_pressed();
        let relayed = self.relay(executor);
        let headless = self.0.headless.count(HeadlessEditors {
            generation: 0,
            editors: self.0.editors.borrow().headless(),
        });
        let moved = self
            .0
            .previewed_heads
            .count(heads_of(self.0.editors.borrow().previewed()));
        saved
            || moved
            || stated
            || stepped
            || closed
            || typed
            || shown
            || noticed
            || held
            || asked
            || pressed
            || relayed
            || headless
            || handed
            || paged
    }

    /// Steps the settings the device itself takes. Whether it answered any.
    fn hold(&self) -> bool {
        let mut settings = self.0.settings.borrow_mut();
        if let Some(core) = &mut *self.0.core_state.borrow_mut()
            && let Some(layers) = core.settings_layers()
        {
            settings.hold(layers);
            if settings.lacks_display_layer() {
                core.make_display_layer();
            }
        }
        settings.step();
        settings
            .take_resolved()
            .is_some_and(|resolved| self.0.device_settings.count(resolved))
    }

    /// Opens the pressed notifications' blocks that wait (`open-pushed`): their organization
    /// asked to open once, if another runs, and each shown once the stack lists it there, or
    /// answered that it did not open past `PRESSED_PATIENCE`. Whether it answered any.
    fn open_pressed(&self) -> bool {
        let pressed = std::mem::take(&mut *self.0.pressed.borrow_mut());
        if pressed.is_empty() {
            return false;
        }
        let now = be_host_base::host::now();
        let showing = self.showing();
        let mut answered = false;
        let mut waiting = Vec::new();
        for mut pressed in pressed {
            if pressed.reply.is_closed() {
                continue;
            }
            let running = crate::running_organization() == Some(pressed.organization);
            let listed = running.then(|| crate::node(pressed.block)).flatten();
            if let Some(node) = listed {
                self.0.editors.borrow_mut().open_block(
                    None,
                    OpenableBlock {
                        block: pressed.block.into_bytes(),
                        block_type: node.content_type.into_bytes(),
                        name: node.metadata.name().unwrap_or_default(),
                        detail: String::new(),
                        at: Vec::new(),
                    },
                    showing,
                );
                let _ = pressed.reply.send(Ok(()));
                answered = true;
                continue;
            }
            if now >= pressed.until {
                let _ = pressed.reply.send(Err(
                    "the notification's block did not open in time".to_owned()
                ));
                answered = true;
                continue;
            }
            if running {
                self.0.editors.borrow_mut().want_listed(pressed.block);
            }
            if !running && !pressed.asked {
                pressed.asked = true;
                let organization = pressed.organization.into_bytes();
                self.with_core(|core| core.ask(CoreCommand::OpenOrganization(organization)));
            }
            waiting.push(pressed);
        }
        self.0.pressed.borrow_mut().extend(waiting);
        answered
    }

    /// Asks the editors again for those waiting on the stack to list their block. Whether it
    /// answered any.
    fn ask_editors(&self) -> bool {
        let shell = self.shell();
        let asks = std::mem::take(&mut *self.0.asks.borrow_mut());
        let mut editors = self.0.editors.borrow_mut();
        let mut answered = false;
        for ask in asks {
            match ask {
                // One the root gave up on is let go of, and no longer searched for.
                Ask::Find(_, answer) if answer.is_closed() => {}
                Ask::Find(text, answer) => match editors.find_blocks(&text) {
                    Some(found) => {
                        let _ = answer.send(found);
                        answered = true;
                    }
                    None => self.0.asks.borrow_mut().push(Ask::Find(text, answer)),
                },
                Ask::EditorOf(shown, answer) => match editors.editor_of(&shown, shell) {
                    Some(editor) => {
                        let _ = answer.send(editor);
                        answered = true;
                    }
                    None => self.0.asks.borrow_mut().push(Ask::EditorOf(shown, answer)),
                },
                Ask::Open(instance, shown, client, answer) => {
                    match editors.open_editor(instance, &shown, client, shell) {
                        Some(opened) => {
                            let _ = answer.send(opened);
                            answered = true;
                        }
                        None => self
                            .0
                            .asks
                            .borrow_mut()
                            .push(Ask::Open(instance, shown, client, answer)),
                    }
                }
            }
        }
        answered
    }

    /// Steps the editors, answering the `forwarded` calls waiting: the first that is still
    /// waited for with what they sent the apps, and any after it with nothing, as it was taken.
    /// Whether it answered one.
    fn relay(&self, executor: &Executor) -> bool {
        let (showing, shell) = (self.showing(), self.shell());
        // Entered, as the core's step is: what the editors' step does may call the host (an
        // artifact's export, a copy rendered for the clipboard).
        let (relayed, leaving) = executor.enter(|| {
            let mut editors = self.0.editors.borrow_mut();
            (editors.step(showing, shell), editors.take_leaving())
        });
        for block in leaving {
            self.with_core(|core| core.ask_to_leave(block));
        }
        let mut held = self.0.relayed.borrow_mut();
        held.extend(
            relayed
                .into_iter()
                .filter(|app| !app.frames.is_empty() || app.broke.is_some()),
        );
        if held.is_empty() {
            return false;
        }
        let mut answered = false;
        for waiting in std::mem::take(&mut *self.0.forwarding.borrow_mut()) {
            match waiting.send(std::mem::take(&mut *held)) {
                Ok(()) => answered = true,
                Err(unanswered) => *held = unanswered,
            }
        }
        answered
    }

    /// Answers the `sign-in-pages` calls waiting with the pages the core asked to open: the
    /// first still waited for with all of them, as `relay` does. Whether it answered one.
    fn page(&self) -> bool {
        let mut held = self.0.pages.borrow_mut();
        if held.is_empty() {
            return false;
        }
        let mut answered = false;
        for waiting in std::mem::take(&mut *self.0.paging.borrow_mut()) {
            match waiting.send(std::mem::take(&mut *held)) {
                Ok(()) => answered = true,
                Err(unanswered) => *held = unanswered,
            }
        }
        answered
    }

    /// This device's id among its account's devices, which an editor opens with.
    fn client(&self) -> Result<Uuid, String> {
        self.with_core(|core| core.client()).unwrap_or_else(|| {
            Err(self
                .0
                .unread
                .borrow()
                .clone()
                .unwrap_or_else(|| "the device's state could not be read".to_owned()))
        })
    }

    /// The session's block, once the core lists it.
    fn showing(&self) -> Option<Uuid> {
        self.with_core(|core| core.showing()).flatten()
    }

    /// The session's block and the editor it opens in, once the core lists it.
    fn shell(&self) -> Option<Shell> {
        self.with_core(|core| {
            let session = core.showing()?;
            Some(Shell {
                session,
                editor: core.session_editor(session)?,
            })
        })
        .flatten()
    }

    /// The core, opened the first time a call needs it, or why it could not be (`unread`,
    /// which `core` shows).
    fn with_core<R>(&self, with: impl FnOnce(&mut dyn Core) -> R) -> Option<R> {
        let mut core = self.0.core_state.borrow_mut();
        if core.is_none() {
            match (self.0.open_core)(DATA) {
                Ok(opened) => {
                    *core = Some(opened);
                    *self.0.unread.borrow_mut() = None;
                }
                Err(error) => {
                    *self.0.unread.borrow_mut() = Some(error);
                    return None;
                }
            }
        }
        core.as_mut().map(|core| with(core.as_mut()))
    }
}

/// Hands the secret of the `make-secret` call `id` over, saying whether it was still waited for.
fn answer_secret(served: &Served, id: u64, secret: Option<CoreSecret>) -> bool {
    let mut waiting = served.secrets.borrow_mut();
    let Some(at) = waiting.iter().position(|(waiting, _)| *waiting == id) else {
        return false;
    };
    let (_, reply) = waiting.remove(at);
    reply.send(secret).is_ok()
}

impl stack::Guest for Stack {
    fn start(&self, config: StartConfig) -> LocalFuture<()> {
        let (device, desktop, device_name) =
            (config.device, config.desktop, config.device_name.clone());
        let dev_workspace = start(config);
        self.0.editors.borrow_mut().start(desktop);
        self.with_core(|core| {
            core.start(CoreStart {
                dev_workspace,
                device,
                device_name,
                desktop,
            });
        });
        Box::pin(async {})
    }

    fn stop(&self) -> LocalFuture<be_wasm_stack_api::StackStopped> {
        // A core not opened yet runs no stack: opening it only to say so is not needed.
        if let Some(core) = self.0.core_state.borrow_mut().as_mut() {
            core.stop();
        }
        Box::pin(crate::stop_and_wait())
    }

    fn saving(&self, seen: u64) -> LocalFuture<SavingState> {
        self.0.saving.get(seen, Rc::clone(&self.0))
    }

    fn state(&self, seen: u64) -> LocalFuture<StackStateShown> {
        self.0.state.get(seen, Rc::clone(&self.0))
    }

    fn block_types(&self, seen: u64) -> LocalFuture<BlockCatalog> {
        self.0.block_types.get(seen, Rc::clone(&self.0))
    }

    fn core(&self, seen: u64) -> LocalFuture<CoreChanges> {
        // Read now, so the step that took the call counts it, or why it could not be read.
        self.with_core(|_| ());
        self.0.core.get(seen, Rc::clone(&self.0))
    }

    fn ask_core(&self, command: CoreCommand) -> LocalFuture<()> {
        match command {
            // The editors run the host components (`Editors::stop_hosting`).
            CoreCommand::StopHosting(block) => self
                .0
                .editors
                .borrow_mut()
                .stop_hosting(Uuid::from_bytes(block)),
            CoreCommand::HostBlock(task) => {
                let (block, block_type) = (task.block, task.block_type);
                self.with_core(|core| core.ask(CoreCommand::HostBlock(task)));
                self.0
                    .editors
                    .borrow_mut()
                    .host(Uuid::from_bytes(block), Uuid::from_bytes(block_type));
            }
            command => {
                self.with_core(|core| core.ask(command));
            }
        }
        Box::pin(async {})
    }

    fn headless_failed(&self, key: u64, why: String) -> LocalFuture<()> {
        self.0.editors.borrow_mut().headless_failed(key, why);
        Box::pin(async {})
    }

    fn headless(&self, seen: u64) -> LocalFuture<HeadlessEditors> {
        self.0.headless.get(seen, Rc::clone(&self.0))
    }

    fn open_headless(&self, instance: u64, key: u64) -> LocalFuture<Result<OpenedEditor, String>> {
        let opened = self.client().and_then(|client| {
            self.0
                .editors
                .borrow_mut()
                .open_headless(instance, key, client)
        });
        Box::pin(async move { opened })
    }

    fn make_secret(&self, command: SecretCommand) -> LocalFuture<Option<CoreSecret>> {
        let id = self.0.next_secret.get();
        self.0.next_secret.set(id + 1);
        let (reply, replied) = oneshot::channel();
        self.0.secrets.borrow_mut().push((id, reply));
        let served = Rc::clone(&self.0);
        let asked = self.with_core(|core| {
            core.make_secret(id, command, &mut |id, secret| {
                answer_secret(&served, id, secret)
            })
        });
        // A core that could not be opened makes none, why reaching `core`.
        if asked.is_none() {
            answer_secret(&self.0, id, None);
        }
        let served = Rc::clone(&self.0);
        Box::pin(async move {
            let secret = replied.await;
            drop(served);
            secret.ok().flatten()
        })
    }

    fn open_block(
        &self,
        opener: Option<be_wasm_stack_api::OpenedIn>,
        block: OpenableBlock,
    ) -> LocalFuture<()> {
        let showing = self.showing();
        let from = opener.map(|opener| (opener.instance, opener.editor));
        self.0.editors.borrow_mut().open_block(from, block, showing);
        Box::pin(async {})
    }

    fn open_pushed(
        &self,
        organization: [u8; 16],
        block: [u8; 16],
    ) -> LocalFuture<Result<(), String>> {
        let (reply, answer) = oneshot::channel();
        self.0.pressed.borrow_mut().push(Pressed {
            organization: Uuid::from_bytes(organization),
            block: Uuid::from_bytes(block),
            until: be_host_base::host::now() + be_wasm_stack_api::PRESSED_PATIENCE,
            asked: false,
            reply,
        });
        let served = Rc::clone(&self.0);
        Box::pin(async move {
            let opened = answer.await;
            drop(served);
            opened.unwrap_or_else(|_| Err("the stack stopped".to_owned()))
        })
    }

    fn thumbnail(&self, block: [u8; 16]) -> LocalFuture<ThumbnailRead> {
        use crate::thumbnails::{Answered, Asked};
        let block = Uuid::from_bytes(block);
        let read = answered(&self.0, |reply| {
            crate::thumbnails::request(block, Asked::Read, move |answer| {
                reply(match answer {
                    Answered::Read(read) => read,
                    Answered::Written(_) => Err("a write answered a read".to_owned()),
                });
            });
        });
        Box::pin(async move {
            let Ok(read) = read.await else {
                return ThumbnailRead::default();
            };
            ThumbnailRead {
                head: read.head.map(head_bytes).unwrap_or_default(),
                source: read.source.unwrap_or_default(),
                kept: read.kept.map(|kept| StoredThumbnail {
                    picture: kept.picture,
                    current: kept.current,
                    app: kept.header.app,
                }),
            }
        })
    }

    fn previewed_heads(&self, seen: u64) -> LocalFuture<PreviewedHeads> {
        self.0.previewed_heads.get(seen, Rc::clone(&self.0))
    }

    fn keep_thumbnail(
        &self,
        block: [u8; 16],
        app: String,
        source: Vec<u8>,
        width: u32,
        height: u32,
        picture: Vec<u8>,
    ) -> LocalFuture<Result<(), String>> {
        use crate::thumbnails::{Answered, Asked};
        let asked = Asked::Write {
            source,
            app,
            width,
            height,
            picture,
        };
        answered(&self.0, |reply| {
            crate::thumbnails::request(Uuid::from_bytes(block), asked, move |answer| {
                reply(match answer {
                    Answered::Written(written) => written,
                    Answered::Read(_) => Err("a read answered a write".to_owned()),
                });
            });
        })
    }

    fn store_dropped(
        &self,
        block: [u8; 16],
        writer: u64,
        chunk: Vec<u8>,
        last: bool,
    ) -> LocalFuture<Result<Option<Vec<u8>>, String>> {
        answered(&self.0, |reply| {
            crate::store_dropped(
                Uuid::from_bytes(block),
                writer,
                chunk,
                last,
                move |stored| {
                    reply(stored.map(|part| {
                        part.map(|part| {
                            be_wasm_ops::wire::encode::<be_wasm_ops::wire::Schema, _>(&part)
                        })
                    }));
                },
            );
        })
    }

    fn find_blocks(&self, text: String) -> LocalFuture<Vec<OpenableBlock>> {
        if let Some(found) = self.0.editors.borrow_mut().find_blocks(&text) {
            return Box::pin(async move { found });
        }
        let (answer, answered) = oneshot::channel();
        self.0.asks.borrow_mut().push(Ask::Find(text, answer));
        let served = Rc::clone(&self.0);
        Box::pin(async move {
            let found = answered.await;
            drop(served);
            found.unwrap_or_default()
        })
    }

    fn editor_of(&self, shown: Shown) -> LocalFuture<Result<EditorApp, String>> {
        let shell = self.shell();
        if let Some(editor) = self.0.editors.borrow_mut().editor_of(&shown, shell) {
            return Box::pin(async move { editor });
        }
        let (answer, answered) = oneshot::channel();
        self.0.asks.borrow_mut().push(Ask::EditorOf(shown, answer));
        let served = Rc::clone(&self.0);
        Box::pin(async move {
            let editor = answered.await;
            drop(served);
            editor.unwrap_or_else(|_| Err("the stack stopped".to_owned()))
        })
    }

    fn open_editor(
        &self,
        instance: u64,
        shown: Shown,
    ) -> LocalFuture<Result<OpenedEditor, String>> {
        let client = match self.client() {
            Ok(client) => client,
            Err(why) => return Box::pin(async move { Err(why) }),
        };
        let shell = self.shell();
        let opened = self
            .0
            .editors
            .borrow_mut()
            .open_editor(instance, &shown, client, shell);
        if let Some(opened) = opened {
            return Box::pin(async move { opened });
        }
        let (answer, answered) = oneshot::channel();
        self.0
            .asks
            .borrow_mut()
            .push(Ask::Open(instance, shown, client, answer));
        let served = Rc::clone(&self.0);
        Box::pin(async move {
            let opened = answered.await;
            drop(served);
            opened.unwrap_or_else(|_| Err("the stack stopped".to_owned()))
        })
    }

    fn tell_shell(&self, instance: u64, editor: u64, messages: Vec<u8>) -> LocalFuture<()> {
        self.0
            .editors
            .borrow_mut()
            .tell_shell(instance, editor, messages);
        Box::pin(async {})
    }

    fn report_editor(&self, instance: u64, editor: u64, state: Vec<u8>) -> LocalFuture<()> {
        self.0
            .editors
            .borrow_mut()
            .report_editor(instance, editor, state);
        Box::pin(async {})
    }

    fn close_editor(&self, instance: u64, editor: u64) -> LocalFuture<()> {
        self.0.editors.borrow_mut().close_editor(instance, editor);
        Box::pin(async {})
    }

    fn let_go(&self, instance: u64) -> LocalFuture<()> {
        self.0.editors.borrow_mut().let_go(instance);
        Box::pin(async {})
    }

    fn forward(&self, instance: u64, frames: Vec<Vec<u8>>) -> LocalFuture<()> {
        self.0.editors.borrow_mut().forward(instance, frames);
        Box::pin(async {})
    }

    fn notices(&self, seen: u64) -> LocalFuture<ShownNotices> {
        self.0.notices.get(seen, Rc::clone(&self.0))
    }

    fn block_names(&self, blocks: Vec<[u8; 16]>) -> LocalFuture<Vec<Option<String>>> {
        let names = blocks
            .into_iter()
            .map(|block| crate::node(Uuid::from_bytes(block))?.metadata.name())
            .collect();
        Box::pin(async move { names })
    }

    fn dismiss_notice(&self, id: u64) -> LocalFuture<()> {
        // With no core to dismiss an account's notice on the server, it goes here alone.
        if self.with_core(|core| core.dismiss_notice(id)).is_none() {
            be_host_base::notices::dismiss(id);
        }
        Box::pin(async {})
    }

    fn lifecycle(&self, change: Lifecycle) -> LocalFuture<()> {
        match change {
            Lifecycle::Hurried => self.0.hurried.set(true),
            Lifecycle::Unhurried => self.0.hurried.set(false),
            Lifecycle::Background
            | Lifecycle::Foreground
            | Lifecycle::Rest { .. }
            | Lifecycle::PushDevice(_)
            | Lifecycle::SavesHeld(_) => {}
        }
        crate::lifecycle(change);
        Box::pin(async {})
    }

    fn editor_asks(&self, seen: u64) -> LocalFuture<EditorAsks> {
        self.0.editor_asks.get(seen, Rc::clone(&self.0))
    }

    fn in_step(&self, seen: u64) -> LocalFuture<InStep> {
        self.0.in_step.get(seen, Rc::clone(&self.0))
    }

    fn device_settings(&self, seen: u64) -> LocalFuture<DeviceSettings> {
        self.0.device_settings.get(seen, Rc::clone(&self.0))
    }

    fn change_displays(&self, change: DisplayChange) -> LocalFuture<()> {
        self.0.settings.borrow_mut().change_displays(change);
        Box::pin(async {})
    }

    fn set_theme(&self, theme: Option<ThemeKind>) -> LocalFuture<()> {
        self.0.settings.borrow_mut().set_theme(theme);
        Box::pin(async {})
    }

    fn push_key(&self) -> LocalFuture<Result<Vec<u8>, String>> {
        answered(&self.0, crate::push_key)
    }

    fn register_push(&self, endpoint: PushEndpoint) -> LocalFuture<Result<(), String>> {
        let endpoint = be_block_protocol::PushEndpoint {
            service: match endpoint.service {
                PushService::WebPush => be_block_protocol::PushService::WebPush,
                PushService::Fcm => be_block_protocol::PushService::Fcm,
            },
            address: endpoint.address,
            p256dh: endpoint.p256dh,
            auth: endpoint.auth,
        };
        let address = endpoint.address.clone();
        let registered = answered(&self.0, |reply| {
            crate::register_push_endpoint(endpoint, reply)
        });
        let stack = self.clone();
        Box::pin(async move {
            let registered = registered.await;
            if registered.is_ok() {
                stack.with_core(|core| core.note_push_address(Some(address)));
            }
            registered
        })
    }

    fn unregister_push(&self, address: String) -> LocalFuture<Result<(), String>> {
        let forgotten = answered(&self.0, |reply| {
            crate::unregister_push_endpoint(address, reply)
        });
        let stack = self.clone();
        Box::pin(async move {
            let forgotten = forgotten.await;
            if forgotten.is_ok() {
                stack.with_core(|core| core.note_push_address(None));
            }
            forgotten
        })
    }

    fn set_push_address(&self, address: Option<String>) -> LocalFuture<Result<(), String>> {
        use crate::device_push::Registration;
        let kept = self
            .with_core(|core| core.keep_push_address(address))
            .unwrap_or_else(|| Err("the stack's state did not open".to_owned()));
        match kept {
            Ok(Registration::Register(endpoint)) => answered(&self.0, |reply| {
                crate::register_push_endpoint(endpoint, reply)
            }),
            Ok(Registration::Forget(address)) => answered(&self.0, |reply| {
                crate::unregister_push_endpoint(address, reply)
            }),
            Ok(Registration::Nothing) => Box::pin(async { Ok(()) }),
            Err(error) => Box::pin(async { Err(error) }),
        }
    }

    /// A sealed push (Android's) its stack cannot open (another organization's, or no stack
    /// running) opens from the refs database, or names nothing and opens its own block, as a
    /// device without a browser shows every push it can decrypt; an opened one (the web's)
    /// shows nothing then.
    fn open_push(
        &self,
        push: ReceivedPush,
    ) -> LocalFuture<Option<be_wasm_stack_api::types::PushedNotification>> {
        let (message, sealed) = match push {
            ReceivedPush::Opened(message) => {
                (be_block_protocol::PushMessage::decode(&message), false)
            }
            ReceivedPush::Sealed(sealed) => (
                self.with_core(|core| {
                    core.unseal_push(&sealed, be_block_commit::now_milliseconds())
                })
                .flatten(),
                true,
            ),
        };
        let Some(message) = message else {
            return Box::pin(async { None });
        };
        let opened = answered(&self.0, |reply| crate::open_push(message.clone(), reply));
        let stack = self.clone();
        Box::pin(async move {
            let shown = match opened.await {
                Ok(opened) => crate::device_push::named_by_stack(opened),
                Err(_) if sealed => stack
                    .with_core(|core| core.open_offline(&message))
                    .unwrap_or_else(crate::device_push::Shown::generic),
                Err(_) => return None,
            };
            let (organization, block) =
                shown.opens.unwrap_or((message.organization, message.block));
            Some(be_wasm_stack_api::types::PushedNotification {
                title: shown.title,
                body: shown.body,
                organization: organization.into_bytes(),
                block: block.into_bytes(),
            })
        })
    }

    fn sign_in_pages(&self) -> LocalFuture<Vec<String>> {
        let held = std::mem::take(&mut *self.0.pages.borrow_mut());
        if !held.is_empty() {
            return Box::pin(async move { held });
        }
        let (answer, answered) = oneshot::channel();
        self.0.paging.borrow_mut().push(answer);
        let served = Rc::clone(&self.0);
        Box::pin(async move {
            let pages = answered.await;
            drop(served);
            pages.unwrap_or_default()
        })
    }

    fn forwarded(&self) -> LocalFuture<Vec<RelayedFrames>> {
        let held = std::mem::take(&mut *self.0.relayed.borrow_mut());
        if !held.is_empty() {
            return Box::pin(async move { held });
        }
        let (answer, answered) = oneshot::channel();
        self.0.forwarding.borrow_mut().push(answer);
        let served = Rc::clone(&self.0);
        Box::pin(async move {
            let relayed = answered.await;
            drop(served);
            relayed.unwrap_or_default()
        })
    }

    fn show_children(
        &self,
        instance: u64,
        editor: u64,
        view: u64,
        children: Vec<ShownChild>,
    ) -> LocalFuture<()> {
        let shell = self.shell();
        self.0
            .editors
            .borrow_mut()
            .show_children(instance, editor, view, children, shell);
        Box::pin(async {})
    }

    fn tell_editor(&self, instance: u64, editor: u64, event: Vec<u8>) -> LocalFuture<()> {
        self.0
            .editors
            .borrow_mut()
            .tell_editor(instance, editor, event);
        Box::pin(async {})
    }

    fn show_panel(&self, instance: u64, editor: u64, panel: Vec<u8>) -> LocalFuture<()> {
        self.0
            .editors
            .borrow_mut()
            .show_panel(instance, editor, panel);
        Box::pin(async {})
    }

    fn assign_size(&self, instance: u64, editor: u64, size: ViewSize) -> LocalFuture<()> {
        self.0
            .editors
            .borrow_mut()
            .assign_size(instance, editor, size);
        Box::pin(async {})
    }

    fn dock(&self, instance: u64, editor: u64, updates: Vec<u8>) -> LocalFuture<()> {
        self.0.editors.borrow_mut().dock(instance, editor, updates);
        Box::pin(async {})
    }
}

/// What the running stack answers `ask` with, or why not; `served` is held while it waits.
fn answered<T: Send + 'static>(
    served: &Rc<Served>,
    ask: impl FnOnce(Box<dyn FnOnce(Result<T, String>) + Send>),
) -> LocalFuture<Result<T, String>> {
    let (reply, answer) = oneshot::channel();
    ask(Box::new(move |result| {
        let _ = reply.send(result);
    }));
    let served = Rc::clone(served);
    Box::pin(async move {
        let answer = answer.await;
        drop(served);
        answer.unwrap_or_else(|_| Err("the stack stopped".to_owned()))
    })
}

/// The heads of `blocks` the graph holds (`previewed-heads`).
fn heads_of(blocks: std::collections::BTreeSet<Uuid>) -> PreviewedHeads {
    let heads = crate::with_seen(|seen| {
        blocks
            .into_iter()
            .filter_map(|block| {
                Some(PreviewedHead {
                    block: block.into_bytes(),
                    head: head_bytes(seen.graph.get(block)?.head?),
                })
            })
            .collect()
    });
    PreviewedHeads {
        generation: 0,
        heads: heads.unwrap_or_default(),
    }
}

fn head_bytes(head: be_block_commit::CommitId) -> Vec<u8> {
    head.hash().as_bytes().to_vec()
}

/// The stack's notices as they stand, each with its report and link, which the root offers.
fn notices_now() -> ShownNotices {
    ShownNotices {
        generation: 0,
        shown: be_host_base::notices::shown()
            .into_iter()
            .map(|notice| Notice {
                id: notice.id,
                failure: notice.failure(),
                message: notice.message,
                report: notice.report,
                link: notice.link,
            })
            .collect(),
    }
}

/// Hands the stack the apps staged on this device that `config` names, and the person's time
/// zone, before its core starts the block stack: answers the dev workspace to open, if any.
fn start(config: StartConfig) -> Option<be_wasm_stack_api::DevWorkspace> {
    let StartConfig {
        dev_workspace,
        device: _,
        desktop: _,
        device_name: _,
        apps,
        build,
        utc_offset,
    } = config;
    be_host_base::platform::set_utc_offset(utc_offset);
    if let Some(build) = build {
        let _ = be_lib_build_id::install_metadata(&build);
    }
    be_host_staged::adopt(
        apps.into_iter()
            .map(|app| be_sdk_manifest::staged::StagedApp {
                id: app.id,
                manifest: app.manifest,
                type_module_tag: app.type_module_tag,
            })
            .collect(),
    );
    crate::stop();
    dev_workspace
}

/// What the Block Stack State panel shows of the stack now, with generation 0.
fn state_now() -> StackStateShown {
    let status = crate::status();
    let identity = crate::identity();
    let count = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
    StackStateShown {
        generation: 0,
        account: identity.map(|(account, _)| account.into_bytes()),
        organization: identity.map(|(_, organization)| organization.into_bytes()),
        running: status.running,
        roots: crate::ready(crate::Query::Roots)
            .then(|| count(crate::query(crate::Query::Roots).len())),
        live_blocks: count(status.blocks),
        waiting: count(status.waiting),
        conflicted: status
            .conflicted
            .iter()
            .map(|block| block.into_bytes())
            .collect(),
        error: status.error,
    }
}

/// Whether the person's changes are saved now, with generation 0 (`Stack::count` counts it).
fn saving_now() -> SavingState {
    let status = crate::status();
    SavingState {
        generation: 0,
        unsaved: status.unsaved > 0,
        saves: status.saves,
        unsent: u32::try_from(status.unsent).unwrap_or(u32::MAX),
        losing: u32::try_from(status.unsaved + status.kept).unwrap_or(u32::MAX),
        sync: status.sync_state(),
    }
}
