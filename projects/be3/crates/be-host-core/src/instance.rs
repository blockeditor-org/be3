//! The block stack's state as the stack's instance serves it (be-host-stack's
//! `instance::Core`): `core`, `ask-core` and `make-secret` answered from a `StackState` over the
//! accounts in the directory the instance was granted, as be-host answers a root from its own;
//! and the settings the device itself takes (`instance::Settings`), held as `HeldSettings`.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use be_block::DisplaySettings;
use be_block_content::Root;
use be_block_input::InputSettings;
use be_host_base::notices;
use be_host_stack::Device;
use be_host_stack::accounts::{ACCOUNTS_FILE, AccountStore};
use be_host_stack::instance::{Answer, Core, Settings, SettingsLayers};
use be_lib_ui_types::{CanvasTouch, ThemeKind};
use be_wasm_host_types::DisplayChange;
use be_wasm_password::Password;
use be_wasm_stack_api::{
    CoreCommand, CoreView, DeviceSettings, HostTask, Keeps, NotOpened, Opening, OpeningFailure,
    SecretCommand,
};
use uuid::Uuid;

use crate::held_settings::HeldSettings;
use crate::secrets::Secrets;
use crate::{StackEvent, StackState, device_settings, workspaces};

/// The stack's state the instance serves, and the secrets a root asked it for.
pub struct InstanceCore {
    /// The directory it was opened in, which the block stack keeps its data in too.
    data: std::path::PathBuf,
    stack: StackState,
    secrets: Secrets,
    /// The browser sign-in pages the stack's state asked to open, until the instance takes them
    /// (`sign-in-pages`).
    pages: Vec<String>,
    /// Whether it runs the block stack for the organization open (`start`, until `stop`).
    running: bool,
    /// The block it was told to host (`core-command.host-block`), whose organization it runs in
    /// place of the one open.
    hosts: Option<HostTask>,
    /// The kind of device it runs on, which a device profile it makes takes (`start`).
    device: be_block::DeviceClass,
    /// What the block stack changed since the last `run`.
    changes: be_host_stack::ChangeWatch,
    /// The address a browser's subscription was registered at, as its host registered it
    /// (`note_push_address`): its host registers it again as each stack connects.
    registered_push: Option<String>,
    /// The accounts it signed out, each until it is told that the server heard.
    signing_out: Vec<be_host_base::host::Mailbox>,
    /// Whether what the stack shows the person may have changed since `view` last built it: a
    /// call that changed its state, a letter delivered, or what the block stack changed.
    dirty: bool,
    /// What `view` read of the block stack as it last built it, which it reads again each time
    /// to tell whether that changed.
    marks: Option<Marks>,
    /// Whether the block stack was connected at the last step, for the endpoint the distributor
    /// gave to be registered again as it connects (`register_kept_push`).
    connected: bool,
    /// Whether the root's apps put away what they hold before the block stack stops.
    apps: Apps,
    /// How many times they were asked to (`Core::leaves`).
    leaves: u64,
    /// How much was watched and called of what it publishes (`watches::asked`) as it last looked.
    asked: u64,
}

/// The root's apps, whose editors' last edits and view state go to the block stack that is to
/// stop for another account or organization, or none.
enum Apps {
    InUse,
    /// Asked to put away what they hold. One that does not is waited for no longer than
    /// `APPS_LIMIT`, which `late` says is over, told through the mailbox held here.
    Asked {
        late: Rc<Cell<bool>>,
        _limit: be_host_base::host::Mailbox,
    },
    PutAway,
}

/// The longest the block stack that is to stop waits for the root's apps, as the host waits for a
/// root it leaves.
const APPS_LIMIT: Duration = Duration::from_secs(1);

/// What the view shows of the block stack that it posts no `Changes` for, each cheap to read
/// again: the unsent edits' part, held so it is never another's, the pairing requests, the
/// connection, and the session shown.
#[derive(Clone, PartialEq)]
struct Marks {
    unsent: Option<be_host_stack::Part<Vec<be_block_client::UnsentBlock>>>,
    pairing: Vec<be_host_stack::PairingRequest>,
    connected: bool,
    signed_out: bool,
    gateway_refusals: u64,
    showing: Option<Uuid>,
    clock_ahead: Option<i64>,
    opening: Option<Opening>,
    attaching: Option<be_wasm_stack_api::Attaching>,
    detaching: Option<be_wasm_stack_api::Detaching>,
}

impl Marks {
    fn read(stack: &StackState) -> Self {
        let status = be_host_stack::status();
        Self {
            unsent: be_host_stack::unsent_part(),
            pairing: be_host_stack::pairing_requests(),
            connected: status.connected,
            signed_out: status.signed_out,
            gateway_refusals: status.gateway_refusals,
            showing: stack.showing,
            clock_ahead: be_host_stack::clock_ahead(),
            opening: stack.opening(),
            attaching: stack.attaching_view(),
            detaching: stack.detaching_view(),
        }
    }

    /// Whether `other` holds what this does, the unsent edits' very part.
    fn same(&self, other: &Self) -> bool {
        let unsent = match (&self.unsent, &other.unsent) {
            (Some(mine), Some(theirs)) => mine.same(theirs),
            (None, None) => true,
            _ => false,
        };
        unsent
            && self.pairing == other.pairing
            && self.connected == other.connected
            && self.signed_out == other.signed_out
            && self.gateway_refusals == other.gateway_refusals
            && self.clock_ahead == other.clock_ahead
            && self.showing == other.showing
            && self.opening == other.opening
            && self.attaching == other.attaching
            && self.detaching == other.detaching
    }
}

impl InstanceCore {
    /// Registers the endpoint the distributor gave this device (`keep_push_address`) with the
    /// server the block stack just connected to: the server keeps one per organization, so
    /// each organization that opens, and each that connects again, has it registered.
    fn register_kept_push(&self) {
        match be_host_stack::device_push::registration(&self.stack.store) {
            Ok(Some(endpoint)) => {
                let registered = be_host_stack::calls::register_push_endpoint(endpoint);
                be_host_stack::spawn_request(async move {
                    if let Err(why) = registered.await {
                        eprintln!(
                            "be-host-core: the push endpoint was not registered again: {why}"
                        );
                    }
                });
            }
            Ok(None) => {}
            Err(why) => eprintln!("be-host-core: the push endpoint cannot be read: {why}"),
        }
    }

    /// Opens the accounts kept in `data` (`accounts.sqlite3`), and the organizations each last
    /// listed (the refs database there, which the block stack goes on keeping), for a run without a UI if `background`
    /// (`StackState::open`).
    pub fn open(data: &str, background: bool) -> Result<Box<dyn Core>, OpeningFailure> {
        let data = Path::new(data);
        let mut stack = AccountStore::open(data.join(ACCOUNTS_FILE))
            .and_then(|store| StackState::open(store, background))
            .map_err(|error| OpeningFailure {
                why: match () {
                    () if error.is_newer() => NotOpened::Newer(Keeps::Accounts),
                    () if error.is_unreadable() => NotOpened::Unreadable(Keeps::Accounts),
                    () => NotOpened::Other,
                },
                detail: error.to_string(),
                tries: None,
            })?;
        stack.workspaces = workspaces::WorkspaceCache::open(data, stack.book.accounts());
        Ok(Box::new(Self {
            data: data.to_owned(),
            stack,
            secrets: Secrets::default(),
            pages: Vec::new(),
            running: false,
            hosts: None,
            device: be_block::DeviceClass::Desktop,
            changes: be_host_stack::ChangeWatch::new(),
            registered_push: None,
            signing_out: Vec::new(),
            connected: false,
            apps: Apps::InUse,
            leaves: 0,
            asked: 0,
            dirty: true,
            marks: None,
        }))
    }

    /// Does what the stack's state asked of its host since it was last heard, then runs the
    /// block stack for the organization open, until what that asked is heard too.
    ///
    /// Before that stops the stack the root's apps put away what they hold, which goes to it
    /// (`Apps`): until then nothing of what was asked is done, nor shown (`view`).
    fn settle(&mut self) {
        loop {
            if self.waits_for_apps() {
                return;
            }
            self.hear();
            self.run();
            if self.stack.events.is_empty() {
                self.stack.keep_clean_mark(crate::stack_settled());
                return;
            }
        }
    }

    /// Whether the block stack that runs is to stop once the root's apps put away what they hold,
    /// asking them to if they were not.
    fn waits_for_apps(&mut self) -> bool {
        let state = &mut self.stack;
        if self.running
            && self.hosts.is_none()
            && state.signed_in
            && std::mem::take(&mut state.scheduled_organization_list)
        {
            state.choose_organization_of(state.account.clone());
        }
        let opened = |event: &StackEvent| {
            matches!(
                event,
                StackEvent::OrganizationOpened | StackEvent::AccountSwitched
            )
        };
        let stops = self.running
            && self.hosts.is_none()
            && (state.events.iter().any(opened)
                || !state.signed_in
                || state.organization.is_none()
                || state.locked());
        let clock = be_host_stack::running_clock().filter(|_| stops);
        match (&self.apps, clock) {
            (Apps::InUse, Some(clock)) => {
                self.leaves += 1;
                let late = Rc::new(Cell::new(false));
                let over = Rc::clone(&late);
                let limit = clock.sleep(APPS_LIMIT);
                self.apps = Apps::Asked {
                    late,
                    _limit: crate::request(limit, move |_, ()| over.set(true)),
                };
                true
            }
            (Apps::Asked { late, .. }, Some(_)) if !late.get() => true,
            _ => {
                self.apps = Apps::InUse;
                false
            }
        }
    }

    /// While it runs the block stack (`start`), does with it what be-host's frame does: none
    /// runs while no account is signed in, no organization is open or the account's keys are
    /// locked, the organizations listed meanwhile; else the one for the organization open runs,
    /// started once it does not already.
    fn run(&mut self) {
        if !self.running {
            return;
        }
        let state = &mut self.stack;
        state.showing = None;
        state.awaited = None;
        if let Some(task) = &self.hosts {
            self.dirty |= !self.changes.take().is_empty();
            if let Some(config) = hosting_config(task, &self.data) {
                be_host_stack::start(config);
            }
            return;
        }
        if !state.signed_in {
            state.stop();
            return;
        }
        if state.organization.is_none() || state.locked() {
            state.stop();
            state.load_organizations_if_needed();
            return;
        }
        state.load_organizations_if_needed();
        let changes = self.changes.take();
        self.dirty |= !changes.is_empty();
        state.root_settings.heard(&changes);
        // What its editors watch of the account, polled and published as be-host's frame does,
        // before the stack starts, which reads what its settings keep offline.
        state.serve_open(&changes);
        // An organization a share link opened: what the one before held goes first.
        if !state.events.is_empty() {
            return;
        }
        if let Some(config) = state.stack_config(self.data.clone()) {
            state.publish_standing();
            be_host_stack::start(config);
        }
        // The session it shows, once the stack lists its block; none while the person chooses
        // another.
        state.serve_attaching(!changes.is_empty());
        state.serve_detaching();
        if state.attaching.is_some() || state.detaching.is_some() {
            // Nothing is made in the account, nor shown of it, before the person answered.
        } else if state.choosing_session {
            state.ensure_settings();
        } else {
            state.awaited = state.ensure_session(self.device.clone(), &state.device_name.clone());
            state.showing = state
                .awaited
                .filter(|session| be_host_stack::node(*session).is_some());
        }
    }

    /// Does what the stack's state asked of its host since it was last heard, as far as an
    /// instance can: the rest is the root's.
    fn hear(&mut self) {
        for event in std::mem::take(&mut self.stack.events) {
            match event {
                // The session ends with this device's endpoint, which the server forgets for the
                // account (`note_push_address`, `keep_push_address`).
                StackEvent::SignedOut {
                    server,
                    token,
                    last,
                    push_address,
                } => {
                    // A browser's subscription, which its host registered, or the endpoint this
                    // device keeps beside its own keys (Android's).
                    let push_address = self.registered_push.clone().or(push_address);
                    let url = server.url();
                    self.signing_out.push(crate::request(
                        be_host_stack::accounts::logout(url, token, push_address),
                        move |stack, _| {
                            if last {
                                stack.store.signed_out(&server);
                            }
                        },
                    ));
                }
                StackEvent::GivenUp(local) => {
                    let forgotten = be_host_stack::refs_in(&self.data)
                        .and_then(|refs| refs.forget("", local, local));
                    if let Err(error) = forgotten {
                        eprintln!("be-host-core: what a detach left was not let go of: {error}");
                    }
                }
                // The root opens it, through its host's `open-page`.
                StackEvent::SignInPage(page) => self.pages.push(page),
                // The block stack of the organization open before stops, and what it published
                // for its editors goes with it: `run` starts the next one's.
                StackEvent::OrganizationOpened | StackEvent::AccountSwitched => {
                    if self.running {
                        self.stack.stop();
                    }
                    be_host_stack::offline_choice::forget();
                    be_host_stack::unread::forget();
                }
            }
        }
    }
}

impl Core for InstanceCore {
    fn view(&mut self) -> Option<CoreView> {
        // The root would let go of the apps it waits for.
        if matches!(self.apps, Apps::Asked { .. }) {
            return None;
        }
        let marks = Marks::read(&self.stack);
        let moved = !self.marks.as_ref().is_some_and(|last| last.same(&marks));
        if !std::mem::take(&mut self.dirty) && !moved {
            return None;
        }
        self.marks = Some(marks);
        Some(self.stack.core_view())
    }

    fn ask(&mut self, command: CoreCommand) {
        self.dirty = true;
        match command {
            CoreCommand::HostBlock(task) => self.hosts = Some(task),
            CoreCommand::TryAgain => self.stack.try_again(),
            CoreCommand::StartOver(keeps) => {
                let unreadable = matches!(
                    self.stack.opening(),
                    Some(Opening::Failed(failure)) if failure.why == NotOpened::Unreadable(keeps)
                );
                if unreadable {
                    // None is started over what is left but by the root's next instance.
                    self.running = false;
                    self.stack.stop();
                    if let Some(config) = self.stack.stack_config(self.data.clone())
                        && let Err(error) = be_host_stack::start_over(&config, keeps)
                    {
                        notices::report(format!(
                            "What this device keeps could not be removed: {error}"
                        ));
                    }
                }
            }
            command => self.stack.core_command(command),
        }
        self.settle();
    }

    fn make_secret(&mut self, id: u64, command: SecretCommand, answer: &mut Answer<'_>) {
        self.dirty = true;
        self.secrets
            .ask(&mut self.stack, vec![(id, command)], &mut *answer);
        self.settle();
    }

    fn step(&mut self, answer: &mut Answer<'_>) {
        let heard = crate::desk().deliver(&mut self.stack);
        self.dirty |= heard;
        let asked = be_host_base::watches::asked();
        let status = be_host_stack::status();
        let was = std::mem::replace(&mut self.connected, status.connected);
        if self.connected && !was {
            self.stack.gateway_passed();
            self.register_kept_push();
        }
        // What it does of its own it does on what it heard, or on what the block stack told: the
        // rest are steps for others (each edit a person types is several).
        if !heard
            && self.connected == was
            && !status.signed_out
            && !self.stack.gateway_refused(&status)
            && !self.changes.any()
            && self.stack.events.is_empty()
            && self.secrets.waiting() == (0, 0)
            && matches!(self.apps, Apps::InUse)
            && std::mem::replace(&mut self.asked, asked) == asked
        {
            self.stack.keep_clean_mark(crate::stack_settled());
            return;
        }
        self.secrets.answer_made(&mut self.stack, &mut &mut *answer);
        // An agent deferred until the organization's last request was answered.
        self.secrets.ask(&mut self.stack, Vec::new(), &mut *answer);
        self.settle();
    }

    fn device(&self) -> Result<Device, String> {
        let client = self.stack.client;
        Ok(Device {
            client,
            settings: self.stack.root_settings.read_from(client),
        })
    }

    fn showing(&self) -> Option<Uuid> {
        self.stack.showing
    }

    fn session_editor(&self, session: Uuid) -> Option<Uuid> {
        self.stack.root_settings.session_editor(session)
    }

    fn ask_to_leave(&mut self, block: Uuid) {
        // One asked about already is answered first.
        if self.stack.leaving.is_none() {
            self.dirty = true;
            self.stack.leaving = Some(block);
        }
    }

    /// The settings' layer blocks this device's settings name.
    fn settings_layers(&self) -> Option<SettingsLayers> {
        let settings = &self.stack.root_settings;
        (self.running && settings.loaded()).then(|| SettingsLayers {
            display: settings.layers(DisplaySettings::CONTENT_TYPE, self.stack.client),
            input: settings.layers(InputSettings::CONTENT_TYPE, self.stack.client),
        })
    }

    fn make_display_layer(&mut self) {
        (self.stack.root_settings).make_display_layer(self.stack.client);
    }

    fn sign_in_pages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pages)
    }

    fn dismiss_notice(&mut self, id: u64) {
        self.stack.dismiss_notice(id);
    }

    fn start(&mut self, start: be_host_stack::instance::CoreStart) {
        self.dirty = true;
        let be_host_stack::instance::CoreStart {
            dev_workspace,
            device,
            device_name,
            desktop,
        } = start;
        self.running = true;
        self.device = device_class(device);
        self.stack.device_name = device_name;
        // The desktop shell is the session's editor, as be-host's `run_desktop_shell` makes it.
        if desktop {
            self.stack.root_settings =
                crate::root_settings::RootSettings::new(be_sdk_manifest::DESKTOP_EDITOR);
        }
        self.stack.resume_organization();
        self.stack.resume_sign_in();
        if let Some(dev) = dev_workspace {
            self.stack.open_dev_workspace(dev.server, dev.token);
        }
        self.settle();
    }

    fn leaves(&self) -> u64 {
        self.leaves
    }

    fn put_away(&mut self, leaves: u64) {
        if leaves == self.leaves && matches!(self.apps, Apps::Asked { .. }) {
            self.apps = Apps::PutAway;
            self.settle();
        }
    }

    fn stop(&mut self) {
        self.dirty = true;
        self.running = false;
        self.stack.ended_cleanly();
    }

    fn unseal_push(&mut self, sealed: &[u8]) -> Option<be_block_protocol::PushMessage> {
        be_host_stack::device_push::unseal(&self.stack.store, sealed)
    }

    fn first_showing(&mut self, message: &be_block_protocol::PushMessage, now: i64) -> bool {
        be_host_stack::device_push::first_showing(&self.stack.store, message, now)
    }

    fn open_offline(
        &mut self,
        message: &be_block_protocol::PushMessage,
    ) -> be_host_stack::device_push::Shown {
        be_host_stack::device_push::open_offline(&self.stack.store, &self.data, message)
    }

    fn keep_push_address(
        &mut self,
        address: Option<String>,
    ) -> Result<be_host_stack::device_push::Registration, String> {
        be_host_stack::device_push::keep_address(&self.stack.store, address)
    }

    fn note_push_address(&mut self, address: Option<String>) {
        self.dirty = true;
        self.registered_push = address;
    }
}

/// The block stack that hosts `task`'s block, unless it runs already.
fn hosting_config(task: &HostTask, data: &Path) -> Option<be_host_stack::Config> {
    let account = task.account;
    let organization = task.organization;
    if be_host_stack::installed_for(account, organization) {
        return None;
    }
    let text = |secret: &Password| {
        secret
            .as_str()
            .expect("a task's credentials are text")
            .to_owned()
    };
    if let Some(token) = &task.gateway {
        be_block_client::authorize([(task.server.as_str(), text(token).as_str())]);
    }
    Some(be_host_stack::Config {
        local: false,
        server_url: task.server.clone(),
        token: text(&task.token),
        account,
        organization,
        identity: task
            .identity
            .as_bytes()
            .try_into()
            .expect("an identity's secret keys are 32 bytes"),
        display_name: String::new(),
        email: String::new(),
        data_dir: data.to_owned(),
        clock: be_block_client::Clock::real(),
    })
}

/// The settings the device itself takes, as the instance holds them: each kind's
/// `HeldSettings`, read again as the stack changes, and what they have the device do.
pub struct InstanceSettings {
    display: HeldSettings<DisplaySettings>,
    input: HeldSettings<InputSettings>,
    /// The remapper block the input settings name, and the remaps read from it.
    remap: crate::remap::Remap,
    /// The remapper block the input settings name, none until they are read.
    remapper: Option<Option<Uuid>>,
    /// Whether what they have the device do changed since `take_resolved`.
    changed: bool,
    /// What the stack changed since the last step.
    changes: be_host_stack::ChangeWatch,
}

impl Default for InstanceSettings {
    fn default() -> Self {
        Self {
            display: HeldSettings::default(),
            input: HeldSettings::default(),
            remap: crate::remap::Remap::default(),
            remapper: None,
            changed: true,
            changes: be_host_stack::ChangeWatch::new(),
        }
    }
}

impl Settings for InstanceSettings {
    fn hold(&mut self, layers: SettingsLayers) {
        self.display.set_layers(layers.display);
        self.input.set_layers(layers.input);
    }

    fn lacks_display_layer(&self) -> bool {
        self.display.lacks_this_device()
    }

    fn change_displays(&mut self, change: DisplayChange) {
        device_settings::change_displays(&mut self.display, &change);
    }

    fn set_theme(&mut self, theme: Option<ThemeKind>) {
        device_settings::set_theme(&mut self.display, theme);
    }

    fn set_canvas_touch(&mut self, touch: CanvasTouch) {
        device_settings::set_canvas_touch(&mut self.display, touch);
    }

    fn step(&mut self) {
        let changes = self.changes.take();
        self.display.heard(&changes);
        self.display.sync();
        self.input.heard(&changes);
        self.input.sync();
        self.changed |= self.display.take_changed();
        if self.input.take_changed() {
            self.changed = true;
            self.remapper = self
                .input
                .read()
                .map(|read| read.layered().remapper.map(|choice| choice.block));
        }
        self.changed |=
            (self.remap).step(self.remapper, &changes, &mut crate::held_settings::Stack);
    }

    fn take_resolved(&mut self) -> Option<DeviceSettings> {
        if !std::mem::take(&mut self.changed) {
            return None;
        }
        let input = self.input.read().filter(|_| self.remap.read());
        Some(DeviceSettings {
            generation: 0,
            display: self
                .display
                .read()
                .map(|read| device_settings::session(&read.layered())),
            input: input
                .map(|read| device_settings::input(&read.layered(), self.remap.run().cloned())),
        })
    }
}

/// The kind of device the stack's instance was told it runs on, as be-block names it.
fn device_class(class: be_wasm_stack_api::DeviceClass) -> be_block::DeviceClass {
    match class {
        be_wasm_stack_api::DeviceClass::Desktop => be_block::DeviceClass::Desktop,
        be_wasm_stack_api::DeviceClass::Phone => be_block::DeviceClass::Phone,
        be_wasm_stack_api::DeviceClass::Tablet => be_block::DeviceClass::Tablet,
        be_wasm_stack_api::DeviceClass::EpaperTablet => be_block::DeviceClass::EpaperTablet,
    }
}
