//! The block stack's state as the stack's instance serves it (be-host-stack's
//! `instance::Core`): `core`, `ask-core` and `make-secret` answered from a `StackState` over the
//! accounts in the directory the instance was granted, as be-host answers a root from its own;
//! and the settings the host applies itself (`instance::Settings`), held as `HeldSettings`.

use std::path::Path;

use be_block::DisplaySettings;
use be_block_content::be_block_model::Document;
use be_block_content::{BlockContent, Layers, Root};
use be_block_input::InputSettings;
use be_host_stack::accounts::{ACCOUNTS_FILE, AccountStore};
use be_host_stack::instance::{Answer, Core, Settings};
use be_wasm_stack_api::{CoreCommand, CoreView, SecretCommand};
use be_wasm_stack_api::{HeldLayers, HeldRemap, LayerSettings, SettingsKind, SettingsWrite};
use uuid::Uuid;

use crate::held_settings::HeldSettings;
use crate::secrets::Secrets;
use crate::{StackEvent, StackState, workspaces};
use be_host_settings::{Kind, LayerContents};

/// The stack's state the instance serves, and the secrets a root asked it for.
pub struct InstanceCore {
    stack: StackState,
    secrets: Secrets,
    /// The browser sign-in pages the stack's state asked to open, until the instance takes them
    /// (`sign-in-pages`).
    pages: Vec<String>,
    /// Whether it runs the block stack for the organization open (`start`, until `stop`).
    running: bool,
    /// The kind of device it runs on, which a device profile it makes takes (`start`).
    device: be_block::DeviceClass,
    /// What the block stack changed since the last `run`.
    changes: be_host_stack::ChangeWatch,
    /// The address a browser's subscription was registered at, as its host registered it
    /// (`note_push_address`): its host registers it again as each stack connects.
    registered_push: Option<String>,
    /// Whether what the stack shows the person may have changed since `view` last built it: a
    /// call that changed its state, a letter delivered, or what the block stack changed.
    dirty: bool,
    /// What `view` read of the block stack as it last built it, which it reads again each time
    /// to tell whether that changed.
    marks: Option<Marks>,
    /// Whether the block stack was connected at the last step, for the endpoint the distributor
    /// gave to be registered again as it connects (`register_kept_push`).
    connected: bool,
}

/// What the view shows of the block stack that it posts no `Changes` for, each cheap to read
/// again: the unsent edits' part, held so it is never another's, the pairing requests, the
/// connection, and the session shown.
#[derive(Clone, PartialEq)]
struct Marks {
    unsent: Option<be_host_stack::Part<Vec<be_block_client::UnsentBlock>>>,
    pairing: Vec<be_host_stack::PairingRequest>,
    connected: bool,
    signed_out: bool,
    showing: Option<Uuid>,
    clock_ahead: Option<i64>,
}

impl Marks {
    fn read(stack: &StackState) -> Self {
        let status = be_host_stack::status();
        Self {
            unsent: be_host_stack::unsent_part(),
            pairing: be_host_stack::pairing_requests(),
            connected: status.connected,
            signed_out: status.signed_out,
            showing: stack.showing,
            clock_ahead: be_host_stack::clock_ahead(),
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
            && self.clock_ahead == other.clock_ahead
            && self.showing == other.showing
    }
}

/// The directory the instance was granted, which the block stack keeps its data in.
const DATA: &str = "/data";

impl InstanceCore {
    /// Registers the endpoint the distributor gave this device (`keep_push_address`) with the
    /// server the block stack just connected to: the server keeps one per organization, so
    /// each organization that opens, and each that connects again, has it registered.
    fn register_kept_push(&self) {
        match be_host_stack::device_push::registration(&self.stack.store) {
            Ok(Some(endpoint)) => be_host_stack::register_push_endpoint(endpoint, |registered| {
                if let Err(why) = registered {
                    eprintln!("be-host-core: the push endpoint was not registered again: {why}");
                }
            }),
            Ok(None) => {}
            Err(why) => eprintln!("be-host-core: the push endpoint cannot be read: {why}"),
        }
    }

    /// Opens the accounts kept in `data` (`accounts.sqlite3`), and the organizations each last
    /// listed (the refs database there).
    pub fn open(data: &str) -> Result<Box<dyn Core>, String> {
        let data = Path::new(data);
        let store =
            AccountStore::open(data.join(ACCOUNTS_FILE)).map_err(|error| error.to_string())?;
        let mut stack = StackState::open(store)?;
        stack.workspaces = workspaces::WorkspaceCache::open(data, stack.book.accounts());
        Ok(Box::new(Self {
            stack,
            secrets: Secrets::default(),
            pages: Vec::new(),
            running: false,
            device: be_block::DeviceClass::Desktop,
            changes: be_host_stack::ChangeWatch::new(),
            registered_push: None,
            connected: false,
            dirty: true,
            marks: None,
        }))
    }

    /// Does what the stack's state asked of its host since it was last heard, then runs the
    /// block stack for the organization open, until what that asked is heard too.
    fn settle(&mut self) {
        loop {
            self.hear();
            self.run();
            if self.stack.events.is_empty() {
                self.stack.keep_clean_mark(crate::stack_settled());
                return;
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
        if !state.signed_in {
            be_host_stack::stop();
            return;
        }
        if std::mem::take(&mut state.scheduled_organization_list) {
            let mut account = state.account.clone();
            account.last_organization_id = None;
            let _ = state.store.set_last_organization(&account, None);
            state.switch_account(account);
        }
        if state.organization.is_none() || state.locked() {
            be_host_stack::stop();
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
        if let Some(config) = state.stack_config(DATA.into()) {
            state.publish_open();
            be_host_stack::start(config);
        }
        // The session it shows, once the stack lists its block; none while the person chooses
        // another.
        if state.choosing_session {
            state.ensure_settings();
        } else {
            state.showing = state
                .ensure_session(self.device, &state.device_name.clone())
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
                    url,
                    token,
                    last: _,
                    push_address,
                } => {
                    // A browser's subscription, which its host registered, or the endpoint this
                    // device keeps beside its own keys (Android's).
                    let push_address = self.registered_push.clone().or(push_address);
                    be_host_base::platform::spawn_request(async move {
                        let _ = be_host_stack::accounts::logout(url, token, push_address).await;
                    });
                }
                // The root opens it, through its host's `open-page`.
                StackEvent::SignInPage(page) => self.pages.push(page),
                // The block stack of the organization open before stops, and what it published
                // for its editors goes with it: `run` starts the next one's.
                StackEvent::OrganizationOpened | StackEvent::AccountSwitched => {
                    if self.running {
                        be_host_stack::stop();
                    }
                    be_host_stack::offline_choice::forget();
                    be_host_stack::unread::forget();
                }
                // Asking the browser to keep a local account's storage is the root's
                // (`host.ask-host`'s `keep-storage`).
                StackEvent::LocalAccountAdded => {}
            }
        }
    }
}

impl Core for InstanceCore {
    fn view(&mut self) -> Option<CoreView> {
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
        self.stack.core_command(command);
        self.settle();
    }

    fn make_secret(&mut self, id: u64, command: SecretCommand, answer: &mut Answer<'_>) {
        self.dirty = true;
        self.secrets
            .ask(&mut self.stack, vec![(id, command)], &mut *answer);
        self.settle();
    }

    fn step(&mut self, answer: &mut Answer<'_>) {
        self.dirty |= crate::desk().deliver(&mut self.stack);
        let connected = be_host_stack::status().connected;
        let was = std::mem::replace(&mut self.connected, connected);
        if connected && !was {
            self.register_kept_push();
        }
        self.secrets.answer_made(&mut self.stack, &mut &mut *answer);
        // An agent deferred until the organization's last request was answered.
        self.secrets.ask(&mut self.stack, Vec::new(), &mut *answer);
        self.settle();
    }

    fn client(&self) -> Result<Uuid, String> {
        Ok(self.stack.client)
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

    /// The layer blocks of `kind` this device's settings name.
    fn settings_layers(&self, kind: SettingsKind) -> Option<Layers> {
        if !self.running {
            return Some(Layers::default());
        }
        let settings = &self.stack.root_settings;
        settings.loaded().then(|| {
            let content_type = match kind {
                SettingsKind::Display => DisplaySettings::CONTENT_TYPE,
                SettingsKind::Input => InputSettings::CONTENT_TYPE,
            };
            settings.layers(content_type, self.stack.client)
        })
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
        if let Some(dev) = dev_workspace {
            self.stack.open_dev_workspace(dev.server, dev.token);
        }
        self.settle();
    }

    fn stop(&mut self) {
        self.dirty = true;
        self.running = false;
        self.stack.ended_cleanly();
    }

    fn unseal_push(&mut self, sealed: &[u8], now: i64) -> Option<be_block_protocol::PushMessage> {
        be_host_stack::device_push::unseal(&self.stack.store, sealed, now)
    }

    fn open_offline(
        &mut self,
        message: &be_block_protocol::PushMessage,
    ) -> be_host_stack::device_push::Shown {
        be_host_stack::device_push::open_offline(
            &self.stack.store,
            std::path::Path::new(be_host_stack::instance::DATA),
            message,
        )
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

/// The settings the host applies itself, as the instance holds them: each kind's
/// `HeldSettings`, read again as the stack changes.
pub struct InstanceSettings {
    display: Held<DisplaySettings>,
    input: Held<InputSettings>,
    /// The remapper block the input settings name, and the remaps read from it.
    remap: crate::remap::Remap,
    /// What the stack changed since the last step.
    changes: be_host_stack::ChangeWatch,
}

impl Default for InstanceSettings {
    fn default() -> Self {
        Self {
            display: Held::default(),
            input: Held::default(),
            remap: crate::remap::Remap::default(),
            changes: be_host_stack::ChangeWatch::new(),
        }
    }
}

impl Settings for InstanceSettings {
    fn hold(&mut self, kind: SettingsKind, layers: Layers) {
        match kind {
            SettingsKind::Display => self.display.held.set_layers(layers),
            SettingsKind::Input => self.input.held.set_layers(layers),
        }
    }

    fn write(&mut self, kind: SettingsKind, writes: Vec<SettingsWrite>) -> Result<(), String> {
        match kind {
            SettingsKind::Display => self.display.write(writes),
            SettingsKind::Input => self.input.write(writes),
        }
    }

    fn step(&mut self) {
        let changes = self.changes.take();
        self.display.step(&changes);
        self.input.step(&changes);
        let chosen = self
            .input
            .held
            .read()
            .map(|read| read.layered().remapper.map(|choice| choice.block));
        self.remap
            .step(chosen, &changes, &mut crate::held_settings::Stack);
    }

    fn held(&self, kind: SettingsKind) -> HeldLayers {
        let read = match kind {
            SettingsKind::Display => self.display.answered.clone(),
            SettingsKind::Input => self.input.answered.clone(),
        };
        HeldLayers {
            generation: 0,
            read,
        }
    }

    fn remap(&self) -> HeldRemap {
        HeldRemap {
            generation: 0,
            read: self.remap.read(),
            run: self.remap.run().cloned(),
        }
    }
}

/// A kind of settings held, and what `held-settings` answers of it.
struct Held<R> {
    held: HeldSettings<R>,
    /// What it last answered, and its encoding: a document's encoding is made anew, its
    /// objects with new ids, each time, so it is encoded again only when the settings changed.
    shown: Option<LayerContents<R>>,
    answered: Option<LayerSettings>,
}

impl<R> Default for Held<R> {
    fn default() -> Self {
        Self {
            held: HeldSettings::default(),
            shown: None,
            answered: None,
        }
    }
}

impl<R: Kind> Held<R> {
    /// Writes `writes`, or none if any one's settings do not decode.
    fn write(&mut self, writes: Vec<SettingsWrite>) -> Result<(), String> {
        let writes = be_host_settings::decode_writes::<R>(writes)?;
        self.held.commit(writes, None);
        self.show();
        Ok(())
    }

    fn step(&mut self, changes: &be_host_stack::Changes) {
        self.held.heard(changes);
        self.held.sync();
        self.show();
    }

    /// Encodes what it holds, if it changed since it was last encoded.
    fn show(&mut self) {
        let read = self.held.read();
        if read == self.shown.as_ref() {
            return;
        }
        self.answered = read.map(|read| LayerSettings {
            every_device: read.every_device.as_ref().map(encoded),
            this_device: read.this_device.as_ref().map(encoded),
        });
        self.shown = read.cloned();
    }
}

fn encoded<R: Kind>(settings: &R) -> Vec<u8> {
    Document::new(settings).encode()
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
