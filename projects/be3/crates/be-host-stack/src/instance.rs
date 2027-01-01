//! The block stack's instance (projects/be3/plans/host_as_platform_adapter.md, The block stack): `be3:stack` served
//! from a guest the root spawns, its stack's objects in the directory its spawner granted it
//! (`/data`) and its type modules spawned through the sandbox it was granted. The editors it opens
//! in apps the root spawned it serves through `Editors`, which be-host-blocks implements, and
//! the block stack as the person deals with it (`core`, `ask-core`, `make-secret`) through
//! `Core`, and the settings for the device itself through `Settings`, whose layers' blocks
//! its core names (`Core::settings_layers`), both of which
//! be-host-core implements, so projects/be3/crates/be-host-stack-instance, its module, builds `Stack` with
//! all three.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::given::Stands;
use be_lib_ui_types::{CanvasTouch, ThemeKind};
use be_wasm_host_types::DisplayChange;
use be_wasm_host_types::{InStep, Lifecycle, Notice, ShownNotices};
use be_wasm_host_types::{PushEndpoint, PushService, ReceivedPush};
use be_wasm_ops::guest::{Executor, LocalFuture};
use be_wasm_ops::ids::BlockId;
use be_wasm_stack_api::{
    BlockCatalog, CoreChanges, CoreCommand, CoreSecret, CoreView, DeviceSettings, Does, DrawnThumbnail,
    EditorApp, EditorAsks, Given, GivenOf, HeadlessEditor, HeadlessEditors, HostedBlock,
    IntrinsicSize, Keeps, NotOpened, OpenableBlock, OpenedEditor, OpenedIn, Opening,
    OpeningFailure, PictureGiven, PictureStands, PlacedAfter, PreviewedHead, PreviewedHeads,
    SavingState, SecretCommand, Shown, ShownChild, StackStateShown, StartConfig, StoredThumbnail,
    ThumbnailRead, stack::exports as stack,
};
use tokio::sync::oneshot;
use uuid::Uuid;

use crate::{Device, seen::Moved};

mod saving;

/// Where the instance keeps what the device keeps beside its blocks: its accounts, and the
/// organizations each last listed.
pub const DATA: &str = "/data";

/// Why a call it had yet to answer as it stopped failed.
const STOPPED: &str = "the stack stopped";

/// How many times a step counts the watches again, at most, for what counting them changed: more
/// waits for the next step, so nothing holds one.
const MAX_COUNTS: usize = 8;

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
/// `StackEditors`, over its `ServedApp`.
pub trait Editors {
    /// The editor that shows `shown`, or why none does; none while the call `after` that may make
    /// its block has yet to come, or the stack may yet list it, which it is asked again for each
    /// step. The session's block opens in the `shell`.
    fn editor_of(
        &mut self,
        shown: &Shown,
        after: Option<PlacedAfter>,
        shell: Option<Shell>,
    ) -> Option<Result<EditorApp, String>>;
    /// Opens `shown`'s editor in the root's `instance`, for `device`, serving it over
    /// the grant `grant` until that ends, or says why
    /// not; none while the stack may yet list its block, as `editor_of`. The `shell`, the
    /// session's editor, shows the dialogs editors ask for.
    fn open_editor(
        &mut self,
        instance: u64,
        shown: &Shown,
        preview: bool,
        grant: &str,
        device: Device,
        shell: Option<Shell>,
    ) -> Option<Result<OpenedEditor, String>>;
    fn tell_shell(&mut self, instance: u64, editor: u64, messages: Vec<u8>);
    fn report_editor(&mut self, instance: u64, editor: u64, state: Vec<u8>);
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
    /// The ids by which the editor `to` knows the blocks the editor `from` knows as `blocks`.
    fn known_as(&self, blocks: Vec<BlockId>, from: (u64, u64), to: (u64, u64)) -> Vec<BlockId>;
    fn show_panel(&mut self, instance: u64, editor: u64, panel: Vec<u8>);
    /// Acts on what the editors raised (a block one opens, a dialog it asks for), the
    /// session's editor being the one showing `showing` (the `shell`, once its editor is
    /// known), and serves the editors what they asked and what the stack changed.
    fn step(&mut self, showing: Option<Uuid>, shell: Option<Shell>);
    /// The blocks the editors asked to leave since this was last called, which the core asks
    /// the person about (`Core::ask_to_leave`).
    fn take_leaving(&mut self) -> Vec<Uuid>;
    /// The editors it wants the root to run with no view (`headless`): the host components of
    /// the blocks this device hosts.
    fn headless(&self) -> Vec<HeadlessEditor>;
    /// Opens the headless editor `key` in the root's `instance`, for `device`
    /// (`open-headless`).
    fn open_headless(
        &mut self,
        instance: u64,
        key: u64,
        grant: &str,
        device: Device,
    ) -> Result<OpenedEditor, String>;
    /// Takes in that the headless editor `key` failed, for `why` (`headless-failed`).
    fn headless_failed(&mut self, key: u64, why: String);
    /// The blocks this device keeps hosting with no editor open (`core-view.hosting`).
    fn kept_hosting(&self) -> Vec<HostedBlock>;
    /// What its editors asked of the root (`editor-asks`), with generation 0 and no leaves, which
    /// the core counts.
    fn editor_asks(&self) -> EditorAsks;
    /// Hosts `block`, of `block_type`, with no editor of it open (`core-command.do`).
    fn host(&mut self, block: Uuid, block_type: Uuid);
    /// Runs the commands of the app that edits `block`, of `block_type`, on it
    /// (`core-command.do`).
    fn command(&mut self, block: Uuid, block_type: Uuid);
    /// How often what the root shows (`show-children`) changed.
    fn shown_changes(&self) -> u64;
    /// The blocks the root shows as previews (`previewed-heads`), and what the pictures it shows of
    /// them were given of other blocks, each in order.
    fn previews(&self) -> (Vec<Uuid>, Vec<PictureGiven>);
    /// What `editor`, opened for a preview, was given of other blocks so far.
    fn given(&self, editor: OpenedIn) -> Option<Vec<Given>>;
    /// Stops hosting `block`, kept hosting (`core-command.stop-hosting`).
    fn stop_hosting(&mut self, block: Uuid);
    /// Why its editors' work keeps a driver waiting (`in-step.busy`): the transfers of blocks
    /// they asked for, and the artifacts they watch being made again, under way.
    fn busy(&self) -> Vec<String>;
    /// How many transfers of blocks they asked for are under way: one cut short may have taken its
    /// block out of one container and not put it in the other, so each counts as unsaved.
    fn transfers(&self) -> usize;
    /// As the stack starts (`start`): whether the session's editor is the desktop shell
    /// (`StartConfig`'s `desktop`).
    fn start(&mut self, desktop: bool);
    /// Each editor it opened, as drive's `running` lists it (`in-step.running`).
    fn running(&self) -> Vec<String>;
    /// The catalog of the apps staged on this device (`block-types`), its generation for the
    /// instance to count: none while the apps staged are those it was last read from.
    fn changed_block_types(&mut self) -> Option<BlockCatalog>;
    /// Opens `block` as the session's editor would, the one showing `showing`.
    fn open_block(&mut self, block: OpenableBlock, showing: Option<Uuid>);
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
    /// This device, as an editor opens for it.
    fn device(&self) -> Result<Device, String>;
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
    /// How many times it was about to stop the block stack for another account or organization, and
    /// waits for the root's apps to put away what they hold (`editor-asks`' `leaves`).
    fn leaves(&self) -> u64;
    /// The root's apps did as it counted `leaves` (`put-away`).
    fn put_away(&mut self, leaves: u64);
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
    /// (`device_push::unseal`): the keys are the core's account store's, as are the pushes shown.
    fn unseal_push(&mut self, sealed: &[u8]) -> Option<be_block_protocol::PushMessage>;
    /// Whether `message` is shown for the first time (`device_push::first_showing`).
    fn first_showing(&mut self, message: &be_block_protocol::PushMessage, now: i64) -> bool;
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
    /// Writes whether fingers draw on canvases on this device (`set-canvas-touch`).
    fn set_canvas_touch(&mut self, touch: CanvasTouch);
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

/// Opens the core over the directory the instance was granted (`DATA`), for a run without a UI if
/// so (`StartConfig::background`), or says why it could
/// not, which `core` shows until it can.
pub type OpenCore = Box<dyn Fn(&str, bool) -> Result<Box<dyn Core>, OpeningFailure>>;

/// What asks for a count of the watches.
#[derive(Default)]
struct Waking {
    /// Something woke the host (`be_host_base::host::wake`) since the last count: a letter, or what
    /// the reader hears of what the worker did (`crate::changes`).
    woken: AtomicBool,
    /// A step runs, which goes on until nothing more changed and asks its host for no other.
    stepping: AtomicBool,
}

struct Served {
    waking: Arc<Waking>,
    /// The editors it serves.
    editors: RefCell<Box<dyn Editors>>,
    /// The asks for an editor that wait for the stack to list their block.
    asks: crate::asks::Asks,
    /// The pressed notifications' blocks that wait for their organization to open and the stack
    /// to list them (`open-pushed`).
    pressed: RefCell<Vec<Pressed>>,
    /// The pages the core asked to open that no `sign-in-pages` call took yet.
    pages: RefCell<Vec<String>>,
    /// The `sign-in-pages` calls waiting for some.
    paging: RefCell<Vec<oneshot::Sender<Vec<String>>>>,
    /// Whether the person's changes are saved (`saving`).
    saving: Watch<SavingState>,
    /// What `saving` tells of it, and when.
    telling: saving::Telling,
    /// What the Block Stack State panel shows (`state`), counted only while it is watched.
    state: Watch<StackStateShown>,
    /// What drive waits on of the stack (`in-step`).
    in_step: Watch<InStep>,
    /// What its editors asked of the root (`editor-asks`).
    editor_asks: Watch<EditorAsks>,
    /// The heads of the blocks shown as previews (`previewed-heads`).
    previewed_heads: Watch<PreviewedHeads>,
    /// How what it tells of stood last, read again once the graph changed.
    previews: RefCell<Previews>,
    /// Whether a hurried stretch is under way (`Lifecycle::Hurried` until `Unhurried`): the stack
    /// seals what its blocks owe as each step ends, and an owed seal is work to wait for.
    hurried: std::cell::Cell<bool>,
    /// Whether the host went to the background, or closes, and has not come back since.
    away: std::cell::Cell<bool>,
    /// The catalog of the apps staged on this device (`block-types`).
    block_types: Watch<BlockCatalog>,
    /// The editors it wants the root to run with no view (`headless`).
    headless: Watch<HeadlessEditors>,
    /// What the stack shows the person (`core`).
    core: CoreWatch,
    /// The blocks kept hosting as `core` last showed them, which the editors hold.
    hosting_shown: RefCell<Vec<be_wasm_stack_api::HostedBlock>>,
    /// Whether it is connected to its server, as `core` last said (`core-view.connected`).
    connected_shown: Cell<bool>,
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
    /// Whether the root runs without a UI (`StartConfig::background`), which the core opens for.
    background: std::cell::Cell<bool>,
    /// The core, once a call needed it.
    core_state: RefCell<Option<Box<dyn Core>>>,
    /// Why it could not be opened, while it cannot, which `core` shows.
    unread: RefCell<Option<OpeningFailure>>,
    /// The `make-secret` calls waiting, by the id the core answers them by.
    secrets: RefCell<Vec<(u64, oneshot::Sender<Option<CoreSecret>>)>>,
    /// The id the next `make-secret` call is handed to the core with.
    next_secret: std::cell::Cell<u64>,
}

/// What the root shows as previews (`Editors::previews`).
#[derive(Default)]
struct Previews {
    changes: crate::ChangeWatch,
    /// `Editors::shown_changes` as they were last read.
    shown: Option<u64>,
    blocks: Vec<Uuid>,
    pictures: Vec<PictureGiven>,
    /// How each thing they show stood last, none for one not known.
    stands: HashMap<GivenOf, Option<Vec<u8>>>,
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
    /// with what changed.
    fn count(&self, now: CoreView) {
        let mut held = self.held.borrow_mut();
        let last = held.as_ref().map(|(view, _)| view);
        if last.is_some_and(|last| !now.differs(last)) {
            return;
        }
        let now = CoreView {
            generation: last.map_or(0, |last| last.generation) + 1,
            ..now
        };
        let changes = now.changes_since(last);
        for watching in std::mem::take(&mut *self.watching.borrow_mut()) {
            let _ = watching.send(changes.clone());
        }
        *held = Some((now, changes));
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
    fn count(&self, now: T) {
        let mut value = self.value.borrow_mut();
        let generation = value.as_ref().map_or(0, T::generation);
        if value
            .as_ref()
            .is_some_and(|value| *value == now.clone().at(generation))
        {
            return;
        }
        let changed = now.at(generation + 1);
        for watching in std::mem::take(&mut *self.watching.borrow_mut()) {
            let _ = watching.send(changed.clone());
        }
        *value = Some(changed);
    }

    /// Whether a call waits for it to change, or it holds nothing yet: a value dear to read is
    /// counted only then.
    fn wanted(&self) -> bool {
        // Those let go of wait no more.
        self.watching
            .borrow_mut()
            .retain(|answer| !answer.is_closed());
        self.value.borrow().is_none() || !self.watching.borrow().is_empty()
    }

    /// The value once it differs from the generation `seen`; `served` is held while it waits,
    /// so the watch is answered before it goes (`count`).
    fn get(&self, seen: u64, served: Rc<Served>) -> LocalFuture<T> {
        if let Some(value) = &*self.value.borrow()
            && value.generation() != seen
        {
            let value = value.clone();
            return be_wasm_ops::guest::waiting(async move { value });
        }
        let (answer, answered) = tokio::sync::oneshot::channel();
        self.watching.borrow_mut().push(answer);
        let changed = async move {
            let value = answered.await;
            drop(served);
            value.expect("a watch is answered before it is let go of")
        };
        // One nothing counted yet is counted for this call.
        match self.value.borrow().is_some() {
            true => be_wasm_ops::guest::waiting(changed),
            false => Box::pin(changed),
        }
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
            waking: Default::default(),
            editors: RefCell::new(Box::new(editors)),
            settings: RefCell::new(Box::new(settings)),
            device_settings: Watch::default(),
            asks: Default::default(),
            pressed: RefCell::default(),
            pages: RefCell::default(),
            paging: RefCell::default(),
            saving: Watch::default(),
            telling: saving::Telling::default(),
            state: Watch::default(),
            in_step: Watch::default(),
            editor_asks: Watch::default(),
            previewed_heads: Watch::default(),
            previews: RefCell::default(),
            hurried: std::cell::Cell::new(false),
            away: std::cell::Cell::new(false),
            block_types: Watch::default(),
            headless: Watch::default(),
            core: CoreWatch::default(),
            hosting_shown: RefCell::default(),
            connected_shown: Cell::default(),
            notices: Watch::default(),
            notices_seen: std::cell::Cell::new(None),
            open_core,
            background: std::cell::Cell::new(false),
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
        let wake = {
            let waking = Arc::clone(&self.0.waking);
            move || {
                if !waking.stepping.load(Ordering::Acquire) {
                    wake();
                }
            }
        };
        let (waking, asks) = (Arc::clone(&self.0.waking), wake.clone());
        be_host_base::host::install_waker(move || {
            waking.woken.store(true, Ordering::Release);
            asks();
        });
        let executor = be_wasm_stack_api::executor(self.clone());
        executor.set_waker(wake);
        executor
    }

    /// Steps `executor` with `inbound`, then answers the watches the step changed, sending the
    /// answers with the step: every change to the stack happens in a step of the guest, so
    /// each is seen by the step it happens in, which goes on until nothing more changed. Most
    /// steps while a person types are the worker's, and change nothing or how much is yet to be
    /// saved alone (`crate::seen::Moved`).
    pub fn step(
        &self,
        executor: &Executor,
        inbound: Vec<Vec<u8>>,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<(), String> {
        be_host_base::host::step_clock();
        self.0.waking.stepping.store(true, Ordering::Release);
        let stepped = self.step_until_still(executor, inbound, outbound);
        self.0.waking.stepping.store(false, Ordering::Release);
        // What is left it asks a step for: what waits for the next one, and what was still
        // changing.
        if self.0.waking.woken.load(Ordering::Acquire) || crate::has_moved() {
            be_host_base::host::wake();
        }
        executor.ask_if_owed();
        stepped
    }

    fn step_until_still(
        &self,
        executor: &Executor,
        inbound: Vec<Vec<u8>>,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<(), String> {
        executor.step(inbound, outbound)?;
        for _ in 0..MAX_COUNTS {
            let moved = crate::take_moved();
            // Both are asked, as each forgets what it answered.
            let (called, woken) = (
                executor.take_called(),
                self.0.waking.woken.swap(false, Ordering::AcqRel),
            );
            match moved {
                _ if called || woken => self.count(executor),
                Some(Moved::Shown) => self.count(executor),
                Some(Moved::Counts) => self.count_kept(executor),
                _ if self.0.telling.take_due() => self.count_kept(executor),
                Some(Moved::Progress) | None => break,
            }
            // Runs what it answered, which may change what is watched.
            executor.step_again(Vec::new(), outbound)?;
        }
        // What the worker is doing, which only what drive waits on and a hurried seal follow:
        // each step may change it, as one that brings the server's answer to a request does
        // (`crate::busy`), though the worker handed over nothing.
        if self.0.hurried.get() || self.0.in_step.wanted() {
            self.count_kept(executor);
            executor.step_again(Vec::new(), outbound)?;
        }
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
            offline: !crate::status().connected,
            running: editors.running(),
        }
    }

    /// Counts what says whether all is saved in the watches, answering those waiting on them.
    fn count_kept(&self, executor: &Executor) {
        self.step_core(executor);
        self.count_saved(executor);
    }

    /// Steps the core, and seals what is owed while hurried.
    fn step_core(&self, executor: &Executor) {
        // Only a core a call opened: opening it, and trying again after it failed, is the
        // calls' (`core`, `ask-core`, `make-secret`, `open-editor`), not every pass's.
        // Entered, as what it does may start a request (listing the organizations, starting
        // the block stack). The core is held only within, as a task polled as `enter` ends may
        // tell it something (`register-push`).
        let pages = executor.enter(|| {
            let mut held = self.0.core_state.borrow_mut();
            let core = held.as_mut()?;
            core.step(&mut |id, secret| answer_secret(&self.0, id, secret));
            Some(core.sign_in_pages())
        });
        self.0
            .pages
            .borrow_mut()
            .extend(pages.into_iter().flatten());
        // While hurried, what its blocks owe is sealed as each step ends, as be-host seals on
        // each hurried frame: only when something is owed and nothing else waits.
        if self.0.hurried.get() {
            crate::seal_owed();
        }
    }

    fn count_saved(&self, executor: &Executor) {
        self.count_saving(executor);
        if self.0.state.wanted() {
            self.0.state.count(state_now());
        }
        if self.0.in_step.wanted() {
            self.0.in_step.count(self.in_step_now());
        }
    }

    /// Takes in what the step changed, then counts it in the watches, answering those waiting on
    /// them.
    fn count(&self, executor: &Executor) {
        // What the core's requests answered, which they posted in the step. Entered, as an answer
        // may start the next request.
        executor.enter(be_host_base::host::deliver);
        self.step_core(executor);
        self.page();
        self.hold();
        // Entered, as one that opens an editor takes the grant it is served over (`Served`).
        executor.enter(|| self.0.asks.step());
        self.open_pressed();
        self.step_editors(executor);
        self.count_saved(executor);
        let core = self.0.core_state.borrow();
        self.0.editor_asks.count(EditorAsks {
            leaves: core.as_ref().map_or(0, |core| core.leaves()),
            ..self.0.editors.borrow().editor_asks()
        });
        drop(core);
        let catalog = self.0.editors.borrow_mut().changed_block_types();
        if let Some(catalog) = catalog {
            self.0.block_types.count(catalog);
        }
        // Built only once something it shows may have changed (`Core::view`).
        let built = match (
            &mut *self.0.core_state.borrow_mut(),
            &*self.0.unread.borrow(),
        ) {
            (Some(core), _) => core.view(),
            // A device whose accounts cannot be read shows why.
            (None, Some(failure)) => Some(CoreView {
                opening: Some(Opening::Failed(failure.clone())),
                ..CoreView::default()
            }),
            (None, None) => None,
        };
        // The blocks kept hosting are the editors' (their host components), shown with the rest.
        let hosting = self.0.editors.borrow().kept_hosting();
        let hosted = *self.0.hosting_shown.borrow() != hosting;
        let connected = crate::status().connected;
        let moved = self.0.connected_shown.replace(connected) != connected || hosted;
        if hosted {
            *self.0.hosting_shown.borrow_mut() = hosting.clone();
        }
        if let Some(view) = built.or_else(|| moved.then(|| self.0.core.view()).flatten()) {
            self.0.core.count(CoreView {
                hosting,
                connected,
                ..view
            });
        }
        // Read again only once they changed.
        let generation = be_host_base::notices::generation();
        if self.0.notices_seen.replace(Some(generation)) != Some(generation) {
            self.0.notices.count(notices_now());
        }
        self.0.headless.count(HeadlessEditors {
            generation: 0,
            editors: self.0.editors.borrow().headless(),
        });
        self.count_previewed();
    }

    /// Counts how what the root shows as previews stands (`previewed-heads`), once that or the graph
    /// changed.
    fn count_previewed(&self) {
        let mut previews = self.0.previews.borrow_mut();
        let previews = &mut *previews;
        let graph = previews.changes.take().graph;
        let shown = self.0.editors.borrow().shown_changes();
        let mut moved = false;
        if previews.shown.replace(shown) != Some(shown) {
            let (blocks, pictures) = self.0.editors.borrow().previews();
            if (&blocks, &pictures) != (&previews.blocks, &previews.pictures) {
                (previews.blocks, previews.pictures) = (blocks, pictures);
                let before = std::mem::take(&mut previews.stands);
                let given = previews.pictures.iter().flat_map(|shown| &*shown.given);
                let given = given.map(|given| given.of.clone());
                // The blocks shown are listed by what shows them; what is inside their pictures, by
                // this.
                let listed = given.clone().filter_map(|of| crate::given::listed_by(&of));
                crate::want(crate::Owner::Previews, listed.collect());
                for of in given.chain(previews.blocks.iter().copied().map(GivenOf::Content)) {
                    let stands = |of: &GivenOf| match before.get(of) {
                        Some(stands) => stands.clone(),
                        None => crate::given::now(of),
                    };
                    previews.stands.entry(of).or_insert_with_key(stands);
                }
                moved = true;
            }
        }
        if graph {
            for (of, stands) in &mut previews.stands {
                let now = crate::given::now(of).or_else(|| match of {
                    GivenOf::Listing(_) => stands.clone(),
                    // One that is listed no more was taken away, where it was before.
                    _ => stands.is_some().then(Vec::new),
                });
                moved |= now != *stands;
                *stands = now;
            }
        }
        if !moved {
            return;
        }
        let now = |of: &GivenOf| previews.stands.get(of)?.as_deref();
        let heads = previews.blocks.iter().filter_map(|block| {
            Some(PreviewedHead {
                block: *block,
                head: now(&GivenOf::Content(*block))?.to_vec(),
            })
        });
        let pictures = previews.pictures.iter().filter_map(|shown| {
            let now = match crate::given::stands(&shown.given, now) {
                Stands::Same => return None,
                Stands::Changed(now) => Some(now),
                Stands::Gone => None,
            };
            Some(PictureStands { id: shown.id, now })
        });
        self.0.previewed_heads.count(PreviewedHeads {
            generation: 0,
            heads: heads.collect(),
            pictures: pictures.collect(),
        });
    }

    /// Counts whether the person's changes are saved, that they are only once they have been for
    /// a moment (`saving::Telling`).
    fn count_saving(&self, executor: &Executor) {
        let now = saving_now(self.0.editors.borrow().transfers());
        let Some(clock) = crate::running_clock() else {
            return self.0.saving.count(now);
        };
        // While hurried or away (closing, too), whoever asks waits for all to be saved, and no one
        // types on and on.
        let at_once = self.0.hurried.get() || self.0.away.get();
        let (last, saves) = (self.0.saving.value.borrow().clone(), crate::status().saves);
        let telling = &self.0.telling;
        let (told, due) = telling.told(now, saves, last.as_ref(), clock.now(), at_once);
        if let Some(due) = due {
            executor.enter(|| telling.wait(&clock, due));
        }
        self.0.saving.count(told)
    }

    /// Steps the settings the device itself takes.
    fn hold(&self) {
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
        if let Some(resolved) = settings.take_resolved() {
            self.0.device_settings.count(resolved);
        }
    }

    /// Opens the pressed notifications' blocks that wait (`open-pushed`): their organization
    /// asked to open once, if another runs, and each shown once the stack lists it there, or
    /// answered that it did not open past `PRESSED_PATIENCE`.
    fn open_pressed(&self) {
        let pressed = std::mem::take(&mut *self.0.pressed.borrow_mut());
        if pressed.is_empty() {
            return;
        }
        let now = be_host_base::host::now();
        let showing = self.showing();
        let mut waiting = Vec::new();
        for mut pressed in pressed {
            if pressed.reply.is_closed() {
                continue;
            }
            let running = crate::running_organization() == Some(pressed.organization);
            let listed = running.then(|| crate::node(pressed.block)).flatten();
            if let Some(node) = listed {
                self.0.editors.borrow_mut().open_block(
                    OpenableBlock {
                        block: pressed.block,
                        block_type: node.content_type,
                        name: node.metadata.name().unwrap_or_default(),
                        contents: false,
                    },
                    showing,
                );
                let _ = pressed.reply.send(Ok(()));
                continue;
            }
            if now >= pressed.until {
                let _ = pressed.reply.send(Err(
                    "the notification's block did not open in time".to_owned()
                ));
                continue;
            }
            if running {
                self.0.editors.borrow_mut().want_listed(pressed.block);
            }
            if !running && !pressed.asked {
                pressed.asked = true;
                let organization = pressed.organization;
                self.with_core(|core| core.ask(CoreCommand::OpenOrganization(organization)));
            }
            waiting.push(pressed);
        }
        self.0.pressed.borrow_mut().extend(waiting);
    }

    /// Steps the editors.
    fn step_editors(&self, executor: &Executor) {
        let (showing, shell) = (self.showing(), self.shell());
        // Entered, as the core's step is: what the editors' step does may call the host (an
        // artifact's export, a copy rendered for the clipboard, an editor's answers).
        let leaving = executor.enter(|| {
            let mut editors = self.0.editors.borrow_mut();
            editors.step(showing, shell);
            editors.take_leaving()
        });
        // The core steps again for what it is asked.
        if !leaving.is_empty() {
            self.0.waking.woken.store(true, Ordering::Release);
        }
        for block in leaving {
            self.with_core(|core| core.ask_to_leave(block));
        }
    }

    /// Answers the `sign-in-pages` calls waiting with the pages the core asked to open: the
    /// first still waited for with all of them, and any after it with none, as they were taken.
    fn page(&self) {
        let mut held = self.0.pages.borrow_mut();
        if held.is_empty() {
            return;
        }
        for waiting in std::mem::take(&mut *self.0.paging.borrow_mut()) {
            if let Err(unanswered) = waiting.send(std::mem::take(&mut *held)) {
                *held = unanswered;
            }
        }
    }

    /// This device, as an editor opens for it.
    fn device(&self) -> Result<Device, String> {
        self.with_core(|core| core.device()).unwrap_or_else(|| {
            Err(self
                .0
                .unread
                .borrow()
                .as_ref()
                .map_or("the device's state could not be read", |failure| {
                    failure.detail.as_str()
                })
                .to_owned())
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

    /// The core, opened the first time a call needs it: none once it could not be, for as long as
    /// the instance runs (`unread`, which `core` shows).
    fn with_core<R>(&self, with: impl FnOnce(&mut dyn Core) -> R) -> Option<R> {
        let mut core = self.0.core_state.borrow_mut();
        if core.is_none() {
            if self.0.unread.borrow().is_some() {
                return None;
            }
            match (self.0.open_core)(DATA, self.0.background.get()) {
                Ok(opened) => *core = Some(opened),
                Err(error) => {
                    *self.0.unread.borrow_mut() = Some(error);
                    return None;
                }
            }
        }
        core.as_mut().map(|core| with(core.as_mut()))
    }
}

/// Removes all that `directory` holds, as long as what kept it from opening, `unread`, and what
/// `again` finds opening it once more are both that what it `keeps` does not read.
fn clear_unreadable(
    directory: &std::path::Path,
    keeps: Keeps,
    unread: Option<OpeningFailure>,
    again: impl FnOnce() -> Option<OpeningFailure>,
) -> std::io::Result<()> {
    let unreadable = |failure: Option<OpeningFailure>| {
        failure.is_some_and(|failure| failure.why == NotOpened::Unreadable(keeps))
    };
    match unreadable(unread) && unreadable(again()) {
        true => clear_directory(directory),
        false => Ok(()),
    }
}

/// Removes all that `directory` holds.
fn clear_directory(directory: &std::path::Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        match entry.file_type()?.is_dir() {
            true => std::fs::remove_dir_all(entry.path())?,
            false => std::fs::remove_file(entry.path())?,
        }
    }
    Ok(())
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
        self.0.background.set(config.background);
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
        Box::pin(crate::stop_and_tell())
    }

    fn saving(&self, seen: u64) -> LocalFuture<SavingState> {
        self.0.saving.get(seen, Rc::clone(&self.0))
    }

    fn state(&self, seen: u64) -> LocalFuture<StackStateShown> {
        // As `in_step`.
        self.0.state.count(state_now());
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
            CoreCommand::StopHosting(block) => self.0.editors.borrow_mut().stop_hosting(block),
            CoreCommand::Do(task) => {
                let (block, block_type, does) = (task.block, task.block_type, task.does);
                self.with_core(|core| core.ask(CoreCommand::Do(task)));
                let mut editors = self.0.editors.borrow_mut();
                match does {
                    Does::Host => editors.host(block, block_type),
                    Does::Command => editors.command(block, block_type),
                }
            }
            // Nothing of the accounts opens without them: all the stack keeps goes, as long as
            // they do not read when they are opened once more.
            CoreCommand::StartOver(keeps @ Keeps::Accounts) => {
                let unread = self.0.unread.borrow().clone();
                let cleared = clear_unreadable(std::path::Path::new(DATA), keeps, unread, || {
                    (self.0.open_core)(DATA, true).err()
                });
                if let Err(error) = cleared {
                    be_host_base::notices::report(format!(
                        "What this device keeps could not be removed: {error}"
                    ));
                }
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

    fn open_headless(
        &self,
        instance: u64,
        key: u64,
        grant: String,
    ) -> LocalFuture<Result<OpenedEditor, String>> {
        let opened = self.device().and_then(|device| {
            self.0
                .editors
                .borrow_mut()
                .open_headless(instance, key, &grant, device)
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

    fn open_block(&self, block: OpenableBlock) -> LocalFuture<()> {
        let showing = self.showing();
        self.0.editors.borrow_mut().open_block(block, showing);
        Box::pin(async {})
    }

    fn open_pushed(&self, organization: Uuid, block: Uuid) -> LocalFuture<Result<(), String>> {
        let (reply, answer) = oneshot::channel();
        self.0.pressed.borrow_mut().push(Pressed {
            organization,
            block,
            until: be_host_base::host::now() + be_wasm_stack_api::PRESSED_PATIENCE,
            asked: false,
            reply,
        });
        let served = Rc::clone(&self.0);
        crate::step_again_in(be_wasm_stack_api::PRESSED_PATIENCE);
        Box::pin(async move {
            let opened = answer.await;
            drop(served);
            opened.unwrap_or_else(|_| Err("the stack stopped".to_owned()))
        })
    }

    fn thumbnail(&self, block: Uuid, light: bool) -> LocalFuture<Result<ThumbnailRead, String>> {
        let read = waited(&self.0, crate::thumbnails::read(block, light));
        Box::pin(async move {
            let read = read.await?;
            let kept = read.kept.map(|kept| StoredThumbnail {
                picture: kept.picture,
                current: kept.current,
                light: kept.header.light,
                empty: kept.header.empty,
                intrinsic: kept.header.intrinsic.map(|size| IntrinsicSize {
                    width: size.width,
                    height: size.height,
                }),
                app: kept.header.app,
                given: kept.given,
            });
            Ok(ThumbnailRead {
                head: match read.head {
                    Some(head) => crate::given::head_bytes(head),
                    None => crate::given::now(&GivenOf::Content(block)).unwrap_or_default(),
                },
                source: read.source.unwrap_or_default(),
                kept,
            })
        })
    }

    fn previewed_heads(&self, seen: u64) -> LocalFuture<PreviewedHeads> {
        self.0.previewed_heads.get(seen, Rc::clone(&self.0))
    }

    fn given(
        &self,
        editors: Vec<OpenedIn>,
        shown: Vec<Given>,
    ) -> LocalFuture<Result<Vec<Given>, String>> {
        let open = self.0.editors.borrow();
        let own: Option<Vec<Vec<Given>>> =
            (editors.into_iter().map(|editor| open.given(editor))).collect();
        let given = own.map(|own| crate::given::merged(own.into_iter().flatten().chain(shown)));
        let closed = || "an editor that drew it is closed".to_owned();
        Box::pin(std::future::ready(given.ok_or_else(closed)))
    }

    fn keep_thumbnail(
        &self,
        block: Uuid,
        drawn: DrawnThumbnail,
        picture: Vec<u8>,
    ) -> LocalFuture<Result<(), String>> {
        let header = be_block::ThumbnailHeader {
            source: drawn.source,
            app: drawn.app,
            light: drawn.light,
            width: drawn.width,
            height: drawn.height,
            empty: drawn.empty,
            intrinsic: drawn.intrinsic.map(|size| be_block::IntrinsicSize {
                width: size.width,
                height: size.height,
            }),
        };
        waited(
            &self.0,
            crate::thumbnails::keep(block, header, drawn.given, picture),
        )
    }

    fn store_dropped(
        &self,
        block: Uuid,
        writer: u64,
        chunk: Vec<u8>,
        last: bool,
    ) -> LocalFuture<Result<Option<Vec<u8>>, String>> {
        let stored = crate::files::store_dropped(block, writer, chunk, last);
        waited(&self.0, async move {
            Ok(stored.await?.map(|part| be_wasm_ops::encode(&part)))
        })
    }

    fn editor_of(
        &self,
        shown: Shown,
        after: Option<PlacedAfter>,
    ) -> LocalFuture<Result<EditorApp, String>> {
        let stack = self.clone();
        let editor = self.0.asks.ask(move || {
            let shell = stack.shell();
            let mut editors = stack.0.editors.borrow_mut();
            editors.editor_of(&shown, after, shell)
        });
        Box::pin(async move { editor.await.unwrap_or_else(|| Err(STOPPED.to_owned())) })
    }

    fn open_editor(
        &self,
        instance: u64,
        shown: Shown,
        preview: bool,
        grant: String,
    ) -> LocalFuture<Result<OpenedEditor, String>> {
        let device = match self.device() {
            Ok(device) => device,
            Err(why) => return Box::pin(async move { Err(why) }),
        };
        let stack = self.clone();
        let opened = self.0.asks.ask(move || {
            let shell = stack.shell();
            let mut editors = stack.0.editors.borrow_mut();
            editors.open_editor(instance, &shown, preview, &grant, device.clone(), shell)
        });
        Box::pin(async move { opened.await.unwrap_or_else(|| Err(STOPPED.to_owned())) })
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

    fn notices(&self, seen: u64) -> LocalFuture<ShownNotices> {
        self.0.notices.get(seen, Rc::clone(&self.0))
    }

    fn block_names(&self, blocks: Vec<Uuid>) -> LocalFuture<Vec<Option<String>>> {
        let names = blocks
            .into_iter()
            .map(|block| crate::node(block)?.metadata.name())
            .collect();
        Box::pin(async move { names })
    }

    fn dismiss_notice(&self, id: u64) -> LocalFuture<()> {
        // With no core to dismiss an account's notice on the server, it goes here alone.
        if self.with_core(|core| core.dismiss_notice(id)).is_none() {
            crate::accounts::notices::dismiss(id);
        }
        Box::pin(async {})
    }

    fn lifecycle(&self, change: Lifecycle) -> LocalFuture<()> {
        match change {
            // Answered once the device holds what was edited.
            Lifecycle::Background => {
                self.0.away.set(true);
                let (done, kept) = oneshot::channel();
                crate::backgrounded(move || {
                    let _ = done.send(());
                });
                return Box::pin(async {
                    let _ = kept.await;
                });
            }
            Lifecycle::Hurried => self.0.hurried.set(true),
            Lifecycle::Unhurried => self.0.hurried.set(false),
            Lifecycle::Foreground => {
                self.0.away.set(false);
                // The person may have approved a sign-in in flight elsewhere meanwhile.
                self.with_core(|core| core.ask(CoreCommand::CheckSignIn));
            }
            Lifecycle::Rest { .. } | Lifecycle::Device(_) | Lifecycle::SavesHeld(_) => {}
        }
        crate::lifecycle(change);
        Box::pin(async {})
    }

    fn put_away(&self, leaves: u64) -> LocalFuture<()> {
        self.with_core(|core| core.put_away(leaves));
        Box::pin(async {})
    }

    fn editor_asks(&self, seen: u64) -> LocalFuture<EditorAsks> {
        self.0.editor_asks.get(seen, Rc::clone(&self.0))
    }

    fn in_step(&self, seen: u64) -> LocalFuture<InStep> {
        // Counted only while someone asks, so what it holds may be from when someone last did.
        self.0.in_step.count(self.in_step_now());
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

    fn set_canvas_touch(&self, touch: CanvasTouch) -> LocalFuture<()> {
        self.0.settings.borrow_mut().set_canvas_touch(touch);
        Box::pin(async {})
    }

    fn push_key(&self) -> LocalFuture<Result<Vec<u8>, String>> {
        waited(&self.0, crate::calls::push_key())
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
        let registered = waited(&self.0, crate::calls::register_push_endpoint(endpoint));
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
        let forgotten = waited(&self.0, crate::calls::unregister_push_endpoint(address));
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
            Ok(Registration::Register(endpoint)) => {
                waited(&self.0, crate::calls::register_push_endpoint(endpoint))
            }
            Ok(Registration::Forget(address)) => {
                waited(&self.0, crate::calls::unregister_push_endpoint(address))
            }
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
    ) -> LocalFuture<Result<Option<be_wasm_stack_api::types::PushedNotification>, String>> {
        let (message, sealed) = match push {
            ReceivedPush::Opened(message) => {
                (be_block_protocol::PushMessage::decode(&message), false)
            }
            ReceivedPush::Sealed(sealed) => {
                match self.with_core(|core| core.unseal_push(&sealed)) {
                    Some(message) => (message, true),
                    None => {
                        return Box::pin(async {
                            Err("the stack's state did not open".to_owned())
                        });
                    }
                }
            }
        };
        let Some(message) = message else {
            return Box::pin(async { Ok(None) });
        };
        let opened = waited(&self.0, crate::open_push(message.clone()));
        let stack = self.clone();
        Box::pin(async move {
            let shown = match opened.await {
                Ok(opened) => crate::device_push::named_by_stack(opened),
                Err(_) if sealed => stack
                    .with_core(|core| core.open_offline(&message))
                    .unwrap_or_else(crate::device_push::Shown::generic),
                Err(_) => return Ok(None),
            };
            let now = be_block_commit::now_milliseconds();
            let first = |core: &mut dyn Core| core.first_showing(&message, now);
            if sealed && !stack.with_core(first).unwrap_or(true) {
                return Ok(None);
            }
            let (organization, block) =
                shown.opens.unwrap_or((message.organization, message.block));
            Ok(Some(be_wasm_stack_api::types::PushedNotification {
                title: shown.title,
                body: shown.body,
                organization,
                block,
            }))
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

    fn known_as(
        &self,
        blocks: Vec<BlockId>,
        from: (u64, u64),
        to: (u64, u64),
    ) -> LocalFuture<Vec<BlockId>> {
        let known = self.0.editors.borrow().known_as(blocks, from, to);
        Box::pin(async move { known })
    }

    fn show_panel(&self, instance: u64, editor: u64, panel: Vec<u8>) -> LocalFuture<()> {
        self.0
            .editors
            .borrow_mut()
            .show_panel(instance, editor, panel);
        Box::pin(async {})
    }
}

/// What `answer` comes to; `served` is held while it waits.
fn waited<T: 'static>(
    served: &Rc<Served>,
    answer: impl crate::Request<Result<T, String>>,
) -> LocalFuture<Result<T, String>> {
    let served = Rc::clone(served);
    Box::pin(async move {
        let answer = answer.await;
        drop(served);
        answer
    })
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

/// Hands the stack the apps staged on this device that `config` names, before its core starts
/// the block stack: answers the dev workspace to open, if any.
fn start(config: StartConfig) -> Option<be_wasm_stack_api::DevWorkspace> {
    let StartConfig {
        dev_workspace,
        device: _,
        desktop: _,
        device_name: _,
        background: _,
        apps,
        build,
    } = config;
    if let Some(build) = build {
        let _ = be_lib_build_id::install_metadata(&build);
    }
    be_host_staged::adopt(
        apps.into_iter()
            .map(|app| be_sdk_manifest::staged::StagedApp {
                id: app.id,
                manifest: app.manifest,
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
        account: identity.map(|(account, _)| account),
        organization: identity.map(|(_, organization)| organization),
        running: status.running,
        roots: crate::ready(crate::Query::Roots)
            .then(|| count(crate::query(crate::Query::Roots).len())),
        live_blocks: count(status.blocks),
        waiting: count(status.waiting),
        conflicted: status.conflicted,
        error: status.error,
    }
}

/// Whether the person's changes are saved now, with generation 0 (`Stack::count` counts it) and
/// never slow (`saving::Telling`): none is while one of the `transfers` their editors asked for is
/// under way (`Editors::transfers`).
pub fn saving_now(transfers: usize) -> SavingState {
    let status = crate::status();
    let unsaved = status.unsaved + transfers;
    SavingState {
        generation: 0,
        unsaved: unsaved > 0,
        slow: false,
        unsent: u32::try_from(status.unsent).unwrap_or(u32::MAX),
        losing: u32::try_from(unsaved + status.kept).unwrap_or(u32::MAX),
        sync: status.sync_state(),
    }
}

#[cfg(test)]
mod tests;
